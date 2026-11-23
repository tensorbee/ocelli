//! Measurements on a held frame. Every expected number is worked by hand
//! from the local rules of `.claude/plans/F-211-design.md` and the DICOM
//! sections each test names, not from a previous run of this route.
//!
//! Spacing: PS3.3 C.7.6.2, Pixel Spacing is "adjacent row spacing
//! (delimiter) adjacent column spacing in mm", and PS3.3 C.7.6.2.1.1 scales
//! the column index by the column spacing and the row index by the row
//! spacing. A page point `(x, y)` is index `(x - 0.5, y - 0.5)` and the
//! plane-local millimetre point `((x - 0.5) * column, (y - 0.5) * row)`.
//! Modality values: PS3.3 C.11.1, `m * SV + b`. Statistics: the F-075
//! population form. Areas: F-074 rectangle and ellipse, F-076 shoelace.
//! Calibration: F-195, PS3.3 C.8.11.4 and C.8.7.5.

use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use ocelli_folder_viewer::{
    HistogramRefusal, ImagePoint, MeasureShape, PreviewError, RegionExtent, SplineBody, SplineType,
    Viewer, ViewerConfig, histogram_frame, histogram_region_frame, livewire_frame, measure_frame,
    parse_livewire_body, region_extent_frame, serve_on, slice, spline_frame,
};

// ---------------------------------------------------------------------------
// Builders. Elements are sorted by tag before they are written.

struct Spec {
    rows: u16,
    columns: u16,
    signed: bool,
    modality: &'static str,
    photometric: &'static str,
    rescale: Option<(&'static str, &'static str)>,
    extra: Vec<((u16, u16), Vec<u8>)>,
    pixels: Vec<u8>,
}

impl Spec {
    fn grid(columns: u16, rows: u16, pixels: &[u16]) -> Self {
        let mut bytes = Vec::new();
        for value in pixels {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        Self {
            rows,
            columns,
            signed: false,
            modality: "OT",
            photometric: "MONOCHROME2",
            rescale: None,
            extra: Vec::new(),
            pixels: bytes,
        }
    }

    fn text(&mut self, tag: (u16, u16), vr: [u8; 2], text: &str) -> Result<(), String> {
        self.extra.push((tag, short_le(tag, vr, &text_pad(text))?));
        Ok(())
    }
}

fn build(spec: Spec) -> Result<Vec<u8>, String> {
    let mut elements: Vec<((u16, u16), Vec<u8>)> = Vec::new();
    let sop = ui(b"1.2.840.10008.5.1.4.1.1.7");
    elements.push(((0x0008, 0x0016), short_le((0x0008, 0x0016), *b"UI", &sop)?));
    elements.push((
        (0x0008, 0x0060),
        short_le((0x0008, 0x0060), *b"CS", &text_pad(spec.modality))?,
    ));
    let unsigned = [
        ((0x0028, 0x0002), 1),
        ((0x0028, 0x0010), spec.rows),
        ((0x0028, 0x0011), spec.columns),
        ((0x0028, 0x0100), 16),
        ((0x0028, 0x0101), 16),
        ((0x0028, 0x0102), 15),
        ((0x0028, 0x0103), u16::from(spec.signed)),
    ];
    for (tag, value) in unsigned {
        elements.push((tag, short_le(tag, *b"US", &value.to_le_bytes())?));
    }
    elements.push((
        (0x0028, 0x0004),
        short_le((0x0028, 0x0004), *b"CS", &text_pad(spec.photometric))?,
    ));
    if let Some((slope, intercept)) = spec.rescale {
        elements.push((
            (0x0028, 0x1052),
            short_le((0x0028, 0x1052), *b"DS", &text_pad(intercept))?,
        ));
        elements.push((
            (0x0028, 0x1053),
            short_le((0x0028, 0x1053), *b"DS", &text_pad(slope))?,
        ));
    }
    elements.extend(spec.extra);
    elements.push((
        (0x7FE0, 0x0010),
        long_le((0x7FE0, 0x0010), *b"OW", &spec.pixels)?,
    ));
    elements.sort_by_key(|(tag, _)| *tag);
    let mut bytes = vec![0_u8; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(file_meta()?);
    for (_, element) in elements {
        bytes.extend(element);
    }
    Ok(bytes)
}

fn file_meta() -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    body.extend(long_le((0x0002, 0x0001), *b"OB", &[0, 1])?);
    body.extend(short_le(
        (0x0002, 0x0002),
        *b"UI",
        &ui(b"1.2.840.10008.5.1.4.1.1.7"),
    )?);
    body.extend(short_le((0x0002, 0x0003), *b"UI", &ui(b"2.25.1"))?);
    body.extend(short_le(
        (0x0002, 0x0010),
        *b"UI",
        &ui(b"1.2.840.10008.1.2.1"),
    )?);
    body.extend(short_le((0x0002, 0x0012), *b"UI", &ui(b"2.25.2"))?);
    let length = u32::try_from(body.len()).map_err(|_| "meta length".to_owned())?;
    let mut meta = short_le((0x0002, 0x0000), *b"UL", &length.to_le_bytes())?;
    meta.extend(body);
    Ok(meta)
}

fn ui(text: &[u8]) -> Vec<u8> {
    let mut value = text.to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(0);
    }
    value
}

fn text_pad(text: &str) -> Vec<u8> {
    let mut value = text.as_bytes().to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(b' ');
    }
    value
}

fn short_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element".to_owned());
    }
    let length = u16::try_from(value.len()).map_err(|_| "element length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

fn long_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element".to_owned());
    }
    let length = u32::try_from(value.len()).map_err(|_| "element length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&[0, 0]);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

/// The 5 by 5 grid `v(c, r) = c + 10 * r`, identity rescale, no spacing.
fn value_grid() -> Result<Vec<u8>, String> {
    let mut pixels = Vec::new();
    for row in 0..5_u16 {
        for column in 0..5_u16 {
            pixels.push(column + 10 * row);
        }
    }
    build(Spec::grid(5, 5, &pixels))
}

fn at(x: f64, y: f64) -> ImagePoint {
    ImagePoint { x, y }
}

fn measured(
    file: &[u8],
    shape: MeasureShape,
    points: &[ImagePoint],
    name: &str,
) -> Result<String, String> {
    measure_frame(file, 0, shape, points)
        .map_err(|error| format!("{name}: refused with {}", error.code()))
}

fn expect(got: Result<String, String>, want: &str, name: &str) -> Result<(), String> {
    let got = got?;
    if got == want {
        Ok(())
    } else {
        Err(format!("{name}: got {got}, wanted {want}"))
    }
}

fn expect_refusal(
    file: &[u8],
    shape: MeasureShape,
    points: &[ImagePoint],
    want: PreviewError,
    name: &str,
) -> Result<(), String> {
    match measure_frame(file, 0, shape, points) {
        Err(error) if error == want => Ok(()),
        Err(error) => Err(format!("{name}: refused with {}", error.code())),
        Ok(json) => Err(format!("{name}: answered {json}")),
    }
}

fn contains(json: &str, part: &str, name: &str) -> Result<(), String> {
    if json.contains(part) {
        Ok(())
    } else {
        Err(format!("{name}: {json} has no {part}"))
    }
}

// ---------------------------------------------------------------------------
// The region rule through `measure_frame`, the composition the route uses.

#[test]
fn measure_rectangle_half_pixel() -> Result<(), String> {
    // AC1. Page (1, 1) and (3, 3) are index (0.5, 0.5) and (2.5, 2.5), so
    // columns and rows 1 and 2: 11, 12, 21, 22. Mean 66 / 4 = 16.5. SD
    // sqrt(101 / 4) = 5.024937810560445, text 5.0. No spacing, so the area
    // is 2 * 2 = 4 px². OT with no Rescale Type names no unit, F-210.
    let file = value_grid()?;
    expect(
        measured(
            &file,
            MeasureShape::Rectangle,
            &[at(1.0, 1.0), at(3.0, 3.0)],
            "rectangle",
        ),
        "{\"shape\":\"rectangle\",\"frame\":0,\"calibration\":{\"source\":\"uncalibrated\"},\
         \"area\":{\"value\":4,\"unit\":\"px²\",\"text\":\"4.00 px²\"},\
         \"stats\":{\"count\":4,\"padding_excluded\":0,\"unit\":\"unspecified\",\"mean\":16.5,\
         \"sd\":5.024937810560445,\"min\":11,\"max\":22,\
         \"text\":\"mean 16.5 unspecified, SD 5.0 unspecified, min 11 unspecified, max 22 unspecified\"}}",
        "rectangle",
    )?;
    // AC2. Page box (0, 0) to (5, 5) is index centre (2, 2), radii 2.5.
    // 21 samples, mean 462 / 21 = 22, SD sqrt(3434 / 21) =
    // 12.787642844707914, min 1, max 43, area PI * 6.25 = 19.634954084936208.
    expect(
        measured(
            &file,
            MeasureShape::Ellipse,
            &[at(0.0, 0.0), at(5.0, 5.0)],
            "ellipse",
        ),
        "{\"shape\":\"ellipse\",\"frame\":0,\"calibration\":{\"source\":\"uncalibrated\"},\
         \"area\":{\"value\":19.634954084936208,\"unit\":\"px²\",\"text\":\"19.63 px²\"},\
         \"stats\":{\"count\":21,\"padding_excluded\":0,\"unit\":\"unspecified\",\"mean\":22,\
         \"sd\":12.787642844707914,\"min\":1,\"max\":43,\
         \"text\":\"mean 22.0 unspecified, SD 12.8 unspecified, min 1 unspecified, max 43 unspecified\"}}",
        "ellipse",
    )?;
    // AC3. Page (0.5, 0.5), (4.5, 0.5), (0.5, 4.5) is index (0, 0), (4, 0),
    // (0, 4): 15 samples with c + r <= 4, sum 220, mean 14.666666666666666,
    // SD 11.897712198383164, min 0, max 40, shoelace area 8 px².
    expect(
        measured(
            &file,
            MeasureShape::Freeform,
            &[at(0.5, 0.5), at(4.5, 0.5), at(0.5, 4.5)],
            "freeform",
        ),
        "{\"shape\":\"freeform\",\"frame\":0,\"calibration\":{\"source\":\"uncalibrated\"},\
         \"area\":{\"value\":8,\"unit\":\"px²\",\"text\":\"8.00 px²\"},\
         \"stats\":{\"count\":15,\"padding_excluded\":0,\"unit\":\"unspecified\",\
         \"mean\":14.666666666666666,\"sd\":11.897712198383164,\"min\":0,\"max\":40,\
         \"text\":\"mean 14.7 unspecified, SD 11.9 unspecified, min 0 unspecified, max 40 unspecified\"}}",
        "freeform",
    )
}

#[test]
fn measure_refuses_a_region_off_the_image() -> Result<(), String> {
    // AC5 through the route function. A rectangle right of the 5 by 5 grid
    // holds no sample, which is `degenerate`, never a mean of 0. A zero
    // width ellipse is `degenerate` from the F-074 area.
    let file = value_grid()?;
    expect_refusal(
        &file,
        MeasureShape::Rectangle,
        &[at(6.0, 1.0), at(9.0, 3.0)],
        PreviewError::Degenerate,
        "outside",
    )?;
    expect_refusal(
        &file,
        MeasureShape::Ellipse,
        &[at(2.0, 1.0), at(2.0, 4.0)],
        PreviewError::Degenerate,
        "flat ellipse",
    )
}

// ---------------------------------------------------------------------------
// The synthetic study: stored HU + 1024, intercept -1024, Pixel Spacing
// `0.7\0.5`, so a row step is 0.7 mm and a column step 0.5 mm.

fn synthetic() -> Result<Vec<u8>, String> {
    slice(0).ok_or_else(|| "no synthetic slice".to_owned())
}

/// The AC6 reply. Page (69, 48) to (71, 49) is index (68.5, 47.5) to
/// (70.5, 48.5): columns 69 and 70 of row 48. Column 69 is 5 from the body
/// centre (64, 48), inside the body and outside the 36 to 144 bone ring, so
/// 40 HU. Column 70 is 6 away, 36, on the ring, 700 HU. Mean 370, SD 330.
/// The mm corners are (68.5 * 0.5, 47.5 * 0.7) and (70.5 * 0.5, 48.5 * 0.7).
/// The width is 35.25 - 34.25 = 1.0 exactly. The height is the f64
/// difference 33.949999999999996 - 33.25 = 0.6999999999999957, so the area
/// value is 0.6999999999999957 and its two-decimal text 0.70 mm².
const SYNTHETIC_RECTANGLE: &str = "{\"shape\":\"rectangle\",\"frame\":0,\
    \"calibration\":{\"source\":\"pixel-spacing\",\"row_mm\":0.7,\"column_mm\":0.5},\
    \"area\":{\"value\":0.6999999999999957,\"unit\":\"mm²\",\"text\":\"0.70 mm²\"},\
    \"stats\":{\"count\":2,\"padding_excluded\":0,\"unit\":\"HU\",\"mean\":370,\"sd\":330,\
    \"min\":40,\"max\":700,\"text\":\"mean 370.0 HU, SD 330.0 HU, min 40 HU, max 700 HU\"}}";

#[test]
fn measure_angle_uses_physical_spacing() -> Result<(), String> {
    // AC7. Arm (14, 10), vertex (10, 10), arm (14, 14). The mm arms are
    // (4 * 0.5, 0) = (2, 0) and (2, 4 * 0.7) = (2, 2.8). The angle is
    // atan2(|2 * 2.8|, 2 * 2) = atan(1.4) = 54.46232220802562 degrees, text
    // 54.5°. In pixels the arms (4, 0) and (4, 4) would give 45°.
    let file = synthetic()?;
    let json = measured(
        &file,
        MeasureShape::Angle,
        &[at(14.0, 10.0), at(10.0, 10.0), at(14.0, 14.0)],
        "angle",
    )?;
    contains(
        &json,
        "\"angle\":{\"value\":54.46232220802562,\"unit\":\"°\",\"text\":\"54.5°\"}",
        "angle",
    )?;
    contains(&json, "\"source\":\"pixel-spacing\"", "angle")
}

#[test]
fn measure_length_is_row_then_column() -> Result<(), String> {
    // AC8. PS3.3 C.7.6.2, row then column. (10, 10) to (14, 14) is
    // hypot(4 * 0.5, 4 * 0.7) = hypot(2, 2.8) = 3.4409301068170506 mm, text
    // 3.4 mm. Horizontal (10, 10) to (14, 10) is 4 columns, 2.0 mm, and
    // vertical (10, 10) to (10, 14) is 4 rows, 2.8 mm. Swapped spacing
    // would give 2.8 mm for the horizontal segment.
    let file = synthetic()?;
    let cases = [
        (
            [at(10.0, 10.0), at(14.0, 14.0)],
            "\"length\":{\"value\":3.4409301068170506,\"unit\":\"mm\",\"text\":\"3.4 mm\"}",
        ),
        (
            [at(10.0, 10.0), at(14.0, 10.0)],
            "\"length\":{\"value\":2,\"unit\":\"mm\",\"text\":\"2.0 mm\"}",
        ),
        (
            [at(10.0, 10.0), at(10.0, 14.0)],
            "\"length\":{\"value\":2.8,\"unit\":\"mm\",\"text\":\"2.8 mm\"}",
        ),
    ];
    for (points, want) in cases {
        let json = measured(&file, MeasureShape::Length, &points, "length")?;
        contains(&json, want, "length")?;
    }
    Ok(())
}

#[test]
fn measure_cobb_acute() -> Result<(), String> {
    // AC9. Lines (10, 10) to (14, 10) and (20, 20) to (24, 16). The mm
    // vectors are (2, 0) and (2, -2.8). The acute angle is
    // atan2(|2 * -2.8|, |2 * 2|) = atan(1.4), text 54.5°, and not the
    // obtuse 180 - 54.5 = 125.5°.
    let file = synthetic()?;
    let json = measured(
        &file,
        MeasureShape::Cobb,
        &[
            at(10.0, 10.0),
            at(14.0, 10.0),
            at(20.0, 20.0),
            at(24.0, 16.0),
        ],
        "cobb",
    )?;
    contains(&json, "\"unit\":\"°\",\"text\":\"54.5°\"}", "cobb")
}

#[test]
fn measure_bidirectional_lengths() -> Result<(), String> {
    // AC10. Long axis (10, 10) to (18, 10), 8 columns, 8 * 0.5 = 4.0 mm.
    // Short axis (14, 8) to (14, 12), 4 rows, 4 * 0.7 = 2.8 mm. The longer
    // is `length` and the shorter `width`, whichever order they arrive in.
    let file = synthetic()?;
    for (name, points) in [
        (
            "long first",
            [
                at(10.0, 10.0),
                at(18.0, 10.0),
                at(14.0, 8.0),
                at(14.0, 12.0),
            ],
        ),
        (
            "short first",
            [
                at(14.0, 8.0),
                at(14.0, 12.0),
                at(10.0, 10.0),
                at(18.0, 10.0),
            ],
        ),
    ] {
        let json = measured(&file, MeasureShape::Bidirectional, &points, name)?;
        contains(
            &json,
            "\"length\":{\"value\":4,\"unit\":\"mm\",\"text\":\"4.0 mm\"}",
            name,
        )?;
        // After the half-pixel shift the rows are 11.5 and 7.5. In f64,
        // 11.5 * 0.7 = 8.049999999999999 and 7.5 * 0.7 = 5.25, so the width
        // is 2.799999999999999, which still rounds to the text 2.8 mm.
        contains(
            &json,
            "\"width\":{\"value\":2.799999999999999,\"unit\":\"mm\",\"text\":\"2.8 mm\"}",
            name,
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Calibration provenance, PS3.3 C.8.11.4 and C.8.7.5, the F-195 order.

fn spaced(attributes: &[((u16, u16), &str)]) -> Result<Vec<u8>, String> {
    let mut spec = Spec::grid(8, 8, &[0; 64]);
    for &(tag, text) in attributes {
        spec.text(tag, *b"DS", text)?;
    }
    build(spec)
}

const PIXEL_SPACING: (u16, u16) = (0x0028, 0x0030);
const IMAGER_SPACING: (u16, u16) = (0x0018, 0x1164);
const MAGNIFICATION: (u16, u16) = (0x0018, 0x1114);

#[test]
fn measure_calibration_provenance() -> Result<(), String> {
    // AC11. A length of 4 columns, page (1, 1) to (5, 1).
    // Imager Pixel Spacing 0.2\0.2 is at the detector and not corrected for
    // magnification (C.8.11.4). The factor 2 is SID over SOD (C.8.7.5), so
    // the patient spacing is 0.2 / 2 = 0.1 mm and the length 4 * 0.1, text
    // 0.4 mm. Multiplying by the factor would give 1.6 mm.
    let segment = [at(1.0, 1.0), at(5.0, 1.0)];
    let imager = spaced(&[(IMAGER_SPACING, "0.2\\0.2"), (MAGNIFICATION, "2")])?;
    let json = measured(&imager, MeasureShape::Length, &segment, "imager")?;
    contains(
        &json,
        "\"calibration\":{\"source\":\"imager-spacing\",\"row_mm\":0.1,\"column_mm\":0.1}",
        "imager",
    )?;
    contains(&json, "\"text\":\"0.4 mm\"", "imager")?;
    // Without the factor, the raw detector spacing 0.2, 4 * 0.2 = 0.8.
    let detector = spaced(&[(IMAGER_SPACING, "0.2\\0.2")])?;
    let json = measured(&detector, MeasureShape::Length, &segment, "detector")?;
    contains(
        &json,
        "\"calibration\":{\"source\":\"detector\",\"row_mm\":0.2,\"column_mm\":0.2}",
        "detector",
    )?;
    contains(
        &json,
        "\"unit\":\"mm at the detector\",\"text\":\"0.8 mm at the detector\"",
        "detector",
    )?;
    // No spacing at all: 4 px, and an angle says square pixels are assumed.
    // Arm (5, 1), vertex (1, 1), arm (5, 5): arms (4, 0) and (4, 4), 45°.
    let bare = spaced(&[])?;
    let json = measured(&bare, MeasureShape::Length, &segment, "uncalibrated")?;
    contains(
        &json,
        "\"calibration\":{\"source\":\"uncalibrated\"}",
        "uncalibrated",
    )?;
    contains(&json, "\"unit\":\"px\",\"text\":\"4.0 px\"", "uncalibrated")?;
    let json = measured(
        &bare,
        MeasureShape::Angle,
        &[at(5.0, 1.0), at(1.0, 1.0), at(5.0, 5.0)],
        "uncalibrated angle",
    )?;
    contains(
        &json,
        "\"text\":\"45.0°, square pixels assumed\"",
        "uncalibrated angle",
    )?;
    // A present Pixel Spacing of 0\0.5 is not strictly positive. It refuses
    // and does not fall through to the usable imager pair beside it.
    for (name, file) in [
        ("zero row", spaced(&[(PIXEL_SPACING, "0\\0.5")])?),
        (
            "zero row beside an imager pair",
            spaced(&[
                (PIXEL_SPACING, "0\\0.5"),
                (IMAGER_SPACING, "0.2\\0.2"),
                (MAGNIFICATION, "2"),
            ])?,
        ),
        ("one value", spaced(&[(PIXEL_SPACING, "0.5")])?),
        (
            "an unusable factor",
            spaced(&[(IMAGER_SPACING, "0.2\\0.2"), (MAGNIFICATION, "two")])?,
        ),
        (
            "a zero factor",
            spaced(&[(IMAGER_SPACING, "0.2\\0.2"), (MAGNIFICATION, "0")])?,
        ),
    ] {
        expect_refusal(
            &file,
            MeasureShape::Length,
            &segment,
            PreviewError::Calibration,
            name,
        )?;
    }
    // F-211 review pass 1, D2. F-195 takes the first present source. A
    // usable Pixel Spacing 0.5\0.5 is chosen, so a later source that cannot
    // be used is never read and cannot refuse it. Four columns are
    // 4 * 0.5 = 2.0 mm.
    for (name, file) in [
        (
            "an unusable factor after Pixel Spacing",
            spaced(&[
                (PIXEL_SPACING, "0.5\\0.5"),
                (IMAGER_SPACING, "0.2\\0.2"),
                (MAGNIFICATION, "two"),
            ])?,
        ),
        (
            "a one-value imager pair after Pixel Spacing",
            spaced(&[(PIXEL_SPACING, "0.5\\0.5"), (IMAGER_SPACING, "0.2")])?,
        ),
    ] {
        let json = measured(&file, MeasureShape::Length, &segment, name)?;
        contains(
            &json,
            "\"calibration\":{\"source\":\"pixel-spacing\",\"row_mm\":0.5,\"column_mm\":0.5}",
            name,
        )?;
        contains(&json, "\"text\":\"2.0 mm\"", name)?;
    }
    // The operator answer after review pass 1, PS3.3 10.7.1.1. Pixel
    // Spacing equal to Imager Pixel Spacing has not been corrected for
    // magnification, so the imager path decides. Four columns:
    // with factor 2, 4 * 0.2 / 2 = 0.4 mm. With no factor, the detector
    // plane 4 * 0.2 = 0.8 mm at the detector. A pair that differs is Pixel
    // Spacing, 4 * 0.5 = 2.0 mm. A present factor that cannot be used
    // refuses on the imager path, beside an equal pair as without Pixel
    // Spacing, by the lead ruling after review pass 1.
    let equal = "0.2\\0.2";
    for (name, file, calibration, text) in [
        (
            "equal with a factor",
            spaced(&[
                (PIXEL_SPACING, equal),
                (IMAGER_SPACING, equal),
                (MAGNIFICATION, "2"),
            ])?,
            "\"calibration\":{\"source\":\"imager-spacing\",\"row_mm\":0.1,\"column_mm\":0.1}",
            "\"text\":\"0.4 mm\"",
        ),
        (
            "equal without a factor",
            spaced(&[(PIXEL_SPACING, equal), (IMAGER_SPACING, equal)])?,
            "\"calibration\":{\"source\":\"detector\",\"row_mm\":0.2,\"column_mm\":0.2}",
            "\"text\":\"0.8 mm at the detector\"",
        ),
        (
            "unequal",
            spaced(&[
                (PIXEL_SPACING, "0.5\\0.5"),
                (IMAGER_SPACING, equal),
                (MAGNIFICATION, "2"),
            ])?,
            "\"calibration\":{\"source\":\"pixel-spacing\",\"row_mm\":0.5,\"column_mm\":0.5}",
            "\"text\":\"2.0 mm\"",
        ),
    ] {
        let json = measured(&file, MeasureShape::Length, &segment, name)?;
        contains(&json, calibration, name)?;
        contains(&json, text, name)?;
    }
    // F-211 review pass 2. A pair that differs only in the row is a
    // corrected Pixel Spacing, 4 columns * 0.2 = 0.8 mm. A pair inside the
    // one spacing tolerance, 0.1430000001 against 0.143 (about 1e-10 mm), is
    // equal and with no factor is the detector plane, 4 * 0.143 = 0.572 mm,
    // text 0.6 mm at the detector.
    let row_only = spaced(&[(PIXEL_SPACING, "0.18\\0.2"), (IMAGER_SPACING, equal)])?;
    let json = measured(
        &row_only,
        MeasureShape::Length,
        &segment,
        "row only differs",
    )?;
    contains(
        &json,
        "\"calibration\":{\"source\":\"pixel-spacing\",\"row_mm\":0.18,\"column_mm\":0.2}",
        "row only differs",
    )?;
    let near = spaced(&[
        (PIXEL_SPACING, "0.1430000001\\0.1430000001"),
        (IMAGER_SPACING, "0.143\\0.143"),
    ])?;
    let json = measured(
        &near,
        MeasureShape::Length,
        &segment,
        "within the tolerance",
    )?;
    contains(
        &json,
        "\"calibration\":{\"source\":\"detector\",\"row_mm\":0.143,\"column_mm\":0.143}",
        "within the tolerance",
    )?;
    contains(
        &json,
        "\"text\":\"0.6 mm at the detector\"",
        "within the tolerance",
    )?;
    // F-211 review pass 3, D1. A Pixel Spacing of 0\0 is present and not
    // usable, so it is refused even beside an Imager Pixel Spacing of
    // 5E-10\5E-10, which agrees with it within the 1e-9 mm tolerance.
    let zero_near = spaced(&[(PIXEL_SPACING, "0\\0"), (IMAGER_SPACING, "5E-10\\5E-10")])?;
    expect_refusal(
        &zero_near,
        MeasureShape::Length,
        &segment,
        PreviewError::Calibration,
        "zero Pixel Spacing beside an agreeing imager pair",
    )?;
    // F-211 review pass 4, D1. Imager Pixel Spacing alone with no factor is
    // the detector row, and a pair it cannot use refuses rather than being
    // measured or read as absent: zero and negative are not strictly
    // positive (C.8.11.4 gives a physical distance), `x\y` is not a Decimal
    // String pair, and one value is not a pair.
    for (name, imager) in [
        ("zero", "0\\0"),
        ("negative", "-0.2\\-0.2"),
        ("unparseable", "x\\y"),
        ("one value", "0.2"),
    ] {
        let file = spaced(&[(IMAGER_SPACING, imager)])?;
        expect_refusal(
            &file,
            MeasureShape::Length,
            &segment,
            PreviewError::Calibration,
            &format!("Imager Pixel Spacing alone, {name}"),
        )?;
    }
    for factor in ["two", "0", "-2"] {
        let file = spaced(&[
            (PIXEL_SPACING, equal),
            (IMAGER_SPACING, equal),
            (MAGNIFICATION, factor),
        ])?;
        expect_refusal(
            &file,
            MeasureShape::Length,
            &segment,
            PreviewError::Calibration,
            &format!("equal with factor {factor}"),
        )?;
    }
    if PreviewError::Calibration.code() != "calibration" {
        return Err("the calibration refusal has the wrong code".to_owned());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Padding, PS3.3 C.7.5.1.1.2.

fn padded(stored: [i16; 4]) -> Result<Vec<u8>, String> {
    let mut spec = Spec::grid(2, 2, &[]);
    spec.pixels = stored
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    spec.signed = true;
    spec.modality = "CT";
    spec.rescale = Some(("1", "-1024"));
    spec.extra.push((
        (0x0028, 0x0120),
        short_le((0x0028, 0x0120), *b"SS", &(-2000_i16).to_le_bytes())?,
    ));
    build(spec)
}

#[test]
fn measure_excludes_padding() -> Result<(), String> {
    // AC12. Pixel Padding Value -2000 in stored space. Stored -2000, 0,
    // -2000, 100: two samples are padding and have no modality value. The
    // other two are 0 - 1024 = -1024 and 100 - 1024 = -924 HU. Mean -974,
    // SD 50. Including padding as -3024 HU would give a mean of -1999.
    let whole = [at(0.0, 0.0), at(2.0, 2.0)];
    let file = padded([-2000, 0, -2000, 100])?;
    let json = measured(&file, MeasureShape::Rectangle, &whole, "padding")?;
    contains(
        &json,
        "\"stats\":{\"count\":2,\"padding_excluded\":2,\"unit\":\"HU\",\"mean\":-974,\"sd\":50,\
         \"min\":-1024,\"max\":-924,\"text\":\"mean -974.0 HU, SD 50.0 HU, min -1024 HU, max -924 HU\"}",
        "padding",
    )?;
    let all = padded([-2000; 4])?;
    expect_refusal(
        &all,
        MeasureShape::Rectangle,
        &whole,
        PreviewError::Degenerate,
        "all padding",
    )
}

// ---------------------------------------------------------------------------
// Refusals of shape and size.

#[test]
fn measure_refuses_a_crossing_outline() -> Result<(), String> {
    // AC13. Page (0.5, 0.5), (4.5, 4.5), (4.5, 0.5), (0.5, 4.5) is index
    // (0, 0), (4, 4), (4, 0), (0, 4): two edges cross at (2, 2). The
    // shoelace area is 0 there while the even-odd rule keeps samples.
    let file = value_grid()?;
    expect_refusal(
        &file,
        MeasureShape::Freeform,
        &[at(0.5, 0.5), at(4.5, 4.5), at(4.5, 0.5), at(0.5, 4.5)],
        PreviewError::SelfIntersecting,
        "figure of eight",
    )?;
    if PreviewError::SelfIntersecting.code() != "self-intersecting"
        || PreviewError::SelfIntersecting.to_string()
            != "This outline crosses itself, so its area is not measured."
    {
        return Err("the crossing refusal has the wrong code or sentence".to_owned());
    }
    // F-211 review pass 1, D1. Index (0, 0), (2, 2), (4, 4), (4, 0),
    // (0, 4): the edge (4, 0) to (0, 4) passes through the vertex (2, 2).
    // Its shoelace area is 0 while the even-odd rule keeps 17 samples, so it
    // is refused like any other crossing.
    expect_refusal(
        &file,
        MeasureShape::Freeform,
        &[
            at(0.5, 0.5),
            at(2.5, 2.5),
            at(4.5, 4.5),
            at(4.5, 0.5),
            at(0.5, 4.5),
        ],
        PreviewError::SelfIntersecting,
        "an edge through a vertex",
    )?;
    // The convex square through the same corners in ring order is measured.
    // Index (0, 0) to (4, 4) holds all 25 samples, area 16 px².
    let json = measured(
        &file,
        MeasureShape::Freeform,
        &[at(0.5, 0.5), at(4.5, 0.5), at(4.5, 4.5), at(0.5, 4.5)],
        "square",
    )?;
    contains(&json, "\"area\":{\"value\":16,", "square")?;
    contains(&json, "\"count\":25,", "square")
}

/// A ring on the border of the page box `(0, 0)` to `(side, side)`, with
/// `vertices` points spread over its four edges. Collinear points on one
/// edge never cross, so the ring is simple.
fn border_ring(side: f64, vertices: usize) -> Vec<ImagePoint> {
    let per_edge = vertices / 4;
    let extra = vertices % 4;
    let mut points = Vec::with_capacity(vertices);
    let corners = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)];
    for (edge, &(x0, y0)) in corners.iter().enumerate() {
        let (x1, y1) = corners.get((edge + 1) % 4).copied().unwrap_or((0.0, 0.0));
        let steps = per_edge + usize::from(edge < extra);
        let count = f64::from(u32::try_from(steps).unwrap_or(1));
        for step in 0..steps {
            let t = f64::from(u32::try_from(step).unwrap_or(0)) / count;
            points.push(at(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t));
        }
    }
    points
}

#[test]
fn measure_bounds_the_region() -> Result<(), String> {
    // AC14. A 4097 by 4096 image. The page box (0, 0) to (4097, 4096)
    // holds 4097 * 4096 = 16781312 samples, above 4096 * 4096 = 16777216,
    // so it is refused `too-large` before any sample is read.
    let big = build(Spec::grid(4097, 4096, &vec![0; 4097 * 4096]))?;
    expect_refusal(
        &big,
        MeasureShape::Rectangle,
        &[at(0.0, 0.0), at(4097.0, 4096.0)],
        PreviewError::TooLarge,
        "box",
    )?;
    // A 260 by 260 image. A freeform on its border has the clipped box
    // 260 * 260 = 67600 samples. 67600 * 3971 = 268439600 > 2^28 =
    // 268435456 is refused. 67600 * 3970 = 268372000 is within the cap, but
    // walking it is slow in a test, so the accepted side is a small ring.
    let wide = build(Spec::grid(260, 260, &vec![0; 260 * 260]))?;
    expect_refusal(
        &wide,
        MeasureShape::Freeform,
        &border_ring(260.0, 3971),
        PreviewError::TooLarge,
        "freeform",
    )?;
    let json = measured(
        &wide,
        MeasureShape::Freeform,
        &border_ring(10.0, 40),
        "small ring",
    )?;
    // Page (0, 0) to (10, 10) is index -0.5 to 9.5, so 10 * 10 samples.
    contains(&json, "\"count\":100,", "small ring")
}

// ---------------------------------------------------------------------------
// The HTTP route.

fn exchange(addr: SocketAddr, request: &[u8]) -> Result<Vec<u8>, String> {
    let mut stream = TcpStream::connect(addr).map_err(|error| error.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .map_err(|error| error.to_string())?;
    stream
        .write_all(request)
        .map_err(|error| error.to_string())?;
    stream
        .shutdown(Shutdown::Write)
        .map_err(|error| error.to_string())?;
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .map_err(|error| error.to_string())?;
    Ok(response)
}

fn split_http(response: &[u8]) -> Result<(String, String), String> {
    let end = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|start| start + 4)
        .ok_or_else(|| "the response has no header".to_owned())?;
    let header = response
        .get(..end)
        .ok_or_else(|| "the response header is short".to_owned())?;
    let body = response
        .get(end..)
        .ok_or_else(|| "the response body is short".to_owned())?;
    Ok((
        String::from_utf8_lossy(header).into_owned(),
        String::from_utf8_lossy(body).into_owned(),
    ))
}

fn header_line(header: &str, name: &str) -> Option<String> {
    header.split("\r\n").find_map(|line| {
        let (key, value) = line.split_once(':')?;
        if key.eq_ignore_ascii_case(name) {
            Some(value.trim().to_owned())
        } else {
            None
        }
    })
}

fn start(viewer: Viewer) -> Result<SocketAddr, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
    let addr = listener.local_addr().map_err(|error| error.to_string())?;
    let viewer = Arc::new(viewer);
    std::thread::spawn(move || {
        let _ = serve_on(listener, viewer);
    });
    Ok(addr)
}

/// The direct viewer and the process server, which decodes on its workers.
fn both_viewers() -> Result<[(&'static str, SocketAddr); 2], String> {
    let config = || ViewerConfig {
        cache_bytes: 8 * 1024 * 1024,
    };
    Ok([
        ("direct", start(Viewer::new(config()))?),
        ("server", start(Viewer::server(config()))?),
    ])
}

fn post_file(addr: SocketAddr, file: &[u8]) -> Result<String, String> {
    let mut request = format!(
        "POST /file HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {len}\r\n\r\n",
        len = file.len()
    )
    .into_bytes();
    request.extend_from_slice(file);
    let (header, _) = split_http(&exchange(addr, &request)?)?;
    header_line(&header, "X-Ocelli-File").ok_or_else(|| format!("no file id in {header}"))
}

fn measure_request(head: &str, body: &[u8]) -> Vec<u8> {
    let mut request = format!(
        "POST /measure HTTP/1.1\r\nHost: 127.0.0.1\r\n{head}Content-Length: {len}\r\n\r\n",
        len = body.len()
    )
    .into_bytes();
    request.extend_from_slice(body);
    request
}

fn ask(
    addr: SocketAddr,
    id: &str,
    shape: &str,
    extra: &str,
    body: &[u8],
) -> Result<(String, String), String> {
    let head =
        format!("X-Ocelli-File: {id}\r\nX-Ocelli-Frame: 0\r\nX-Ocelli-Shape: {shape}\r\n{extra}");
    split_http(&exchange(addr, &measure_request(&head, body))?)
}

fn refused_with(reply: &(String, String), status: &str, code: &str) -> bool {
    reply.0.starts_with(&format!("HTTP/1.1 {status} "))
        && header_line(&reply.0, "X-Ocelli-Error").as_deref() == Some(code)
}

#[test]
fn measure_route_synthetic_rectangle() -> Result<(), String> {
    // AC6, the reply of `SYNTHETIC_RECTANGLE`, through the route and
    // through the function the route composes.
    let file = synthetic()?;
    expect(
        measured(
            &file,
            MeasureShape::Rectangle,
            &[at(69.0, 48.0), at(71.0, 49.0)],
            "function",
        ),
        SYNTHETIC_RECTANGLE,
        "function",
    )?;
    for (name, addr) in both_viewers()? {
        let id = post_file(addr, &file)?;
        let reply = ask(addr, &id, "rectangle", "", b"69,48 71,49")?;
        if !reply.0.starts_with("HTTP/1.1 200 ") || reply.1 != SYNTHETIC_RECTANGLE {
            return Err(format!("{name}: {} {}", reply.0, reply.1));
        }
    }
    Ok(())
}

#[test]
fn measure_points_body_is_bounded() -> Result<(), String> {
    // AC15. The body is ASCII `x,y` pairs separated by one space. Anything
    // else, or the wrong count for the shape, is 400 `points`.
    let file = synthetic()?;
    let too_many: Vec<String> = (0..4001).map(|index| format!("{index},1")).collect();
    let too_many = too_many.join(" ");
    for (name, addr) in both_viewers()? {
        let id = post_file(addr, &file)?;
        let cases: [(&str, &str, Vec<u8>); 12] = [
            ("empty", "length", Vec::new()),
            ("one pair for a length", "length", b"1,1".to_vec()),
            (
                "three pairs for a length",
                "length",
                b"1,1 2,2 3,3".to_vec(),
            ),
            ("two pairs for an angle", "angle", b"1,1 2,2".to_vec()),
            ("three pairs for a Cobb", "cobb", b"1,1 2,2 3,3".to_vec()),
            ("two pairs for a freeform", "freeform", b"1,1 2,2".to_vec()),
            (
                "4001 pairs for a freeform",
                "freeform",
                too_many.clone().into_bytes(),
            ),
            ("a half pair", "length", b"1,1 2,".to_vec()),
            ("three numbers", "length", b"1,1 2,2,2".to_vec()),
            ("not a number", "length", b"1,1 NaN,2".to_vec()),
            ("infinity", "length", b"1,1 inf,2".to_vec()),
            (
                "a non-ASCII byte",
                "length",
                "1,1 2,\u{00e9}".as_bytes().to_vec(),
            ),
        ];
        for (case, shape, body) in cases {
            let reply = ask(addr, &id, shape, "", &body)?;
            if !refused_with(&reply, "400", "points") {
                return Err(format!("{name} {case}: {}", reply.0));
            }
        }
        // A Part 10 file sent as the points is not a point list.
        let reply = ask(addr, &id, "length", "", &file)?;
        if !refused_with(&reply, "400", "points") {
            return Err(format!("{name}: a file was read as points: {}", reply.0));
        }
        // A declared body over 256 KiB is refused before it is read.
        let head = format!(
            "POST /measure HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Ocelli-File: {id}\r\nX-Ocelli-Shape: freeform\r\nContent-Length: {len}\r\n\r\n",
            len = 256 * 1024 + 1
        );
        let reply = split_http(&exchange(addr, head.as_bytes())?)?;
        if !refused_with(&reply, "400", "points") {
            return Err(format!("{name}: a long body was read: {}", reply.0));
        }
        // An unknown or missing shape is a header refusal. The unknown
        // token must be one `MeasureShape::from_token` rejects, because
        // phase 1 made circle a measured kind: the plan's consumer map
        // extends POST /measure with Circle, and the Compatibility
        // section says the gained tokens are exactly the ones
        // `from_token` accepts and a stale page asking for an unknown
        // shape rides the route's existing refusal. So "circle" with
        // two points now answers 200 by design, and the unknown case
        // reads "sphere", a token no arm of `from_token` names.
        let reply = ask(addr, &id, "sphere", "", b"1,1 2,2")?;
        if !refused_with(&reply, "400", "header") {
            return Err(format!("{name}: an unknown shape: {}", reply.0));
        }
        let head = format!("X-Ocelli-File: {id}\r\n");
        let reply = split_http(&exchange(addr, &measure_request(&head, b"1,1 2,2"))?)?;
        if !refused_with(&reply, "400", "header") {
            return Err(format!("{name}: no shape: {}", reply.0));
        }
        // The control: the same id answers a well-formed list.
        let reply = ask(addr, &id, "length", "", b"10,10 14,14")?;
        if !reply.0.starts_with("HTTP/1.1 200 ") || !reply.1.contains("\"text\":\"3.4 mm\"") {
            return Err(format!(
                "{name}: a good list was refused: {} {}",
                reply.0, reply.1
            ));
        }
    }
    Ok(())
}

#[test]
fn measure_ignores_window_headers() -> Result<(), String> {
    // AC16. Statistics are modality values, so a window, a preset or invert
    // on the request does not move them.
    let file = synthetic()?;
    for (name, addr) in both_viewers()? {
        let id = post_file(addr, &file)?;
        let plain = ask(addr, &id, "rectangle", "", b"69,48 71,49")?;
        let windowed = ask(
            addr,
            &id,
            "rectangle",
            "X-Ocelli-Window-Center: 500\r\nX-Ocelli-Window-Width: 10\r\nX-Ocelli-Window-Function: SIGMOID\r\nX-Ocelli-Invert: 1\r\n",
            b"69,48 71,49",
        )?;
        let preset = ask(
            addr,
            &id,
            "rectangle",
            "X-Ocelli-Window-Preset: bone\r\n",
            b"69,48 71,49",
        )?;
        if plain.1 != SYNTHETIC_RECTANGLE || windowed.1 != plain.1 || preset.1 != plain.1 {
            return Err(format!(
                "{name}: a window changed the statistics: {} {} {}",
                plain.1, windowed.1, preset.1
            ));
        }
    }
    Ok(())
}

#[test]
fn measure_route_takes_only_a_held_id() -> Result<(), String> {
    // AC20. The file is posted once and named by id.
    let file = synthetic()?;
    let viewers = both_viewers()?;
    for (name, addr) in viewers {
        let reply = split_http(&exchange(
            addr,
            &measure_request("X-Ocelli-Shape: length\r\n", b"10,10 14,14"),
        )?)?;
        if !refused_with(&reply, "400", "header") {
            return Err(format!("{name}: no id was not refused: {}", reply.0));
        }
        let id = post_file(addr, &file)?;
        let first = ask(addr, &id, "length", "", b"10,10 14,14")?;
        let second = ask(addr, &id, "length", "", b"10,10 14,14")?;
        let sources = [
            header_line(&first.0, "X-Ocelli-Source"),
            header_line(&second.0, "X-Ocelli-Source"),
        ];
        if sources != [Some("decoded".to_owned()), Some("held".to_owned())] {
            return Err(format!("{name}: sources were {sources:?}"));
        }
        // A repeated request with the same points returns the same reply.
        if first.1 != second.1 || !first.1.contains("3.4 mm") {
            return Err(format!(
                "{name}: a repeated measure differed: {} {}",
                first.1, second.1
            ));
        }
    }
    // An id from another viewer.
    let id = post_file(viewers[0].1, &file)?;
    let reply = ask(viewers[1].1, &id, "length", "", b"10,10 14,14")?;
    if !refused_with(&reply, "410", "file-gone") {
        return Err(format!("another viewer's id was served: {}", reply.0));
    }
    // An evicted id. The budget holds one decoded synthetic frame at most,
    // so posting more files pushes the first one out.
    let small = start(Viewer::new(ViewerConfig {
        cache_bytes: file.len() + 1024,
    }))?;
    let first = post_file(small, &file)?;
    for _ in 0..3 {
        let _ = post_file(small, &file)?;
    }
    let reply = ask(small, &first, "length", "", b"10,10 14,14")?;
    if !refused_with(&reply, "410", "file-gone") {
        return Err(format!("an evicted id was served: {}", reply.0));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// F-213, the region window. The minimum, maximum and count come from the
// same walk the rectangle statistics use, so its pixel-centre rule, its
// padding exclusion and its size cap are the ones tested above.

/// The 4 by 4 grid of stored `row * 4 + column`, slope 1, intercept -1024,
/// with an optional Pixel Padding Value in stored space.
fn region_grid(padding: Option<u16>) -> Result<Vec<u8>, String> {
    let mut pixels = Vec::new();
    for row in 0..4_u16 {
        for column in 0..4_u16 {
            pixels.push(row * 4 + column);
        }
    }
    let mut spec = Spec::grid(4, 4, &pixels);
    spec.modality = "CT";
    spec.rescale = Some(("1", "-1024"));
    if let Some(value) = padding {
        spec.extra.push((
            (0x0028, 0x0120),
            short_le((0x0028, 0x0120), *b"US", &value.to_le_bytes())?,
        ));
    }
    build(spec)
}

fn extent(file: &[u8], rect: [f64; 4], name: &str) -> Result<RegionExtent, String> {
    region_extent_frame(file, 0, rect)
        .map_err(|error| format!("{name}: refused with {}", error.code()))
}

fn region_refused(file: &[u8], rect: [f64; 4], name: &str) -> Result<(), String> {
    match region_extent_frame(file, 0, rect) {
        Err(PreviewError::Region) => Ok(()),
        Err(error) => Err(format!("{name}: refused with {}", error.code())),
        Ok(found) => Err(format!("{name}: answered {found:?}")),
    }
}

#[test]
fn region_extent_counts_pixel_centres_in_modality_units() -> Result<(), String> {
    // AC9. Page `0.5,0.5,2.5,1.5` is index (0, 0) to (2, 1), so the centres
    // of columns 0, 1 and 2 on rows 0 and 1 are inside the closed rectangle.
    // Stored 0, 1, 2, 4, 5, 6. PS3.3 C.11.1, Table C.11-1, the Rescale
    // Intercept row: output units = m * SV + b = SV - 1024. The extremes are
    // -1024 and -1018 over 6 samples. Reading stored values would give 0
    // and 6.
    let file = region_grid(None)?;
    let want = RegionExtent {
        min: -1024.0,
        max: -1018.0,
        count: 6,
    };
    let found = extent(&file, [0.5, 0.5, 2.5, 1.5], "forward")?;
    if found != want {
        return Err(format!("forward: {found:?}, wanted {want:?}"));
    }
    // The corners are sorted, so the reversed drag is the same rectangle.
    let reversed = extent(&file, [2.5, 1.5, 0.5, 0.5], "reversed")?;
    if reversed != want {
        return Err(format!("reversed: {reversed:?}, wanted {want:?}"));
    }
    // Off the image, and inside one pixel without reaching its centre at
    // page (0.5, 0.5): no sample, so the region error.
    region_refused(&file, [-5.0, -5.0, -1.0, -1.0], "off the image")?;
    region_refused(&file, [0.6, 0.6, 0.9, 0.9], "no centre")?;
    // PS3.3 C.7.5.1.1.2. With Pixel Padding Value 0 the stored 0 is padding
    // and has no modality value. Five samples remain and the least is
    // 1 - 1024 = -1023.
    let padded = region_grid(Some(0))?;
    let found = extent(&padded, [0.5, 0.5, 2.5, 1.5], "padded")?;
    let want = RegionExtent {
        min: -1023.0,
        max: -1018.0,
        count: 5,
    };
    if found != want {
        return Err(format!("padded: {found:?}, wanted {want:?}"));
    }
    // Only the padding sample is inside, so nothing is left to window.
    region_refused(&padded, [0.5, 0.5, 0.5, 0.5], "only padding")?;
    // The walk is the rectangle statistic's: the same rectangle measured
    // reports the same count, minimum and maximum.
    let json = measured(
        &file,
        MeasureShape::Rectangle,
        &[at(0.5, 0.5), at(2.5, 1.5)],
        "statistics",
    )?;
    contains(&json, "\"count\":6,", "statistics")?;
    contains(&json, "\"min\":-1024,\"max\":-1018,", "statistics")
}

fn region_request(head: &str, body: &[u8]) -> Vec<u8> {
    let mut request = format!(
        "POST /region HTTP/1.1\r\nHost: 127.0.0.1\r\n{head}Content-Length: {len}\r\n\r\n",
        len = body.len()
    )
    .into_bytes();
    request.extend_from_slice(body);
    request
}

#[test]
fn the_region_route_returns_the_extent() -> Result<(), String> {
    // AC10. The AC9 object posted once, then the rectangle by id.
    let file = region_grid(None)?;
    for (name, addr) in both_viewers()? {
        let id = post_file(addr, &file)?;
        let head = format!(
            "X-Ocelli-File: {id}\r\nX-Ocelli-Frame: 0\r\nX-Ocelli-Region: 0.5,0.5,2.5,1.5\r\n"
        );
        let reply = split_http(&exchange(addr, &region_request(&head, b""))?)?;
        if !reply.0.starts_with("HTTP/1.1 200 ")
            || reply.1 != "{\"min\":-1024,\"max\":-1018,\"count\":6}"
        {
            return Err(format!("{name}: {} {}", reply.0, reply.1));
        }
        for (case, region) in [
            ("three numbers", "0.5,0.5,2.5"),
            ("five numbers", "0.5,0.5,2.5,1.5,1"),
            ("a word", "a,0.5,2.5,1.5"),
            ("not finite", "inf,0.5,2.5,1.5"),
            ("empty", ""),
        ] {
            let head = format!("X-Ocelli-File: {id}\r\nX-Ocelli-Region: {region}\r\n");
            let reply = split_http(&exchange(addr, &region_request(&head, b""))?)?;
            if !refused_with(&reply, "400", "header") {
                return Err(format!("{name} {case}: {}", reply.0));
            }
        }
        let missing = format!("X-Ocelli-File: {id}\r\n");
        let reply = split_http(&exchange(addr, &region_request(&missing, b""))?)?;
        if !refused_with(&reply, "400", "header") {
            return Err(format!("{name} no region: {}", reply.0));
        }
        let reply = split_http(&exchange(
            addr,
            &region_request("X-Ocelli-Region: 0.5,0.5,2.5,1.5\r\n", b""),
        )?)?;
        if !refused_with(&reply, "400", "header") {
            return Err(format!("{name} no id: {}", reply.0));
        }
        // The route takes no file, so a body beside the id is refused.
        let reply = split_http(&exchange(addr, &region_request(&head_with(&id), &file))?)?;
        if !refused_with(&reply, "400", "header") {
            return Err(format!("{name} with a body: {}", reply.0));
        }
        let head = format!("X-Ocelli-File: {id}\r\nX-Ocelli-Region: 0.6,0.6,0.9,0.9\r\n");
        let reply = split_http(&exchange(addr, &region_request(&head, b""))?)?;
        if !refused_with(&reply, "400", "region") {
            return Err(format!("{name} no centre: {}", reply.0));
        }
    }
    Ok(())
}

fn head_with(id: &str) -> String {
    format!("X-Ocelli-File: {id}\r\nX-Ocelli-Region: 0.5,0.5,2.5,1.5\r\n")
}

// ---------------------------------------------------------------------------
// F-248, the histogram. Every expected number is worked by hand from
// PS3.3 C.11.1, C.7.5.1.1.2 and C.7.6.16 and the transcribed bin rules of
// `crates/ocelli-geom/src/stats.rs`, never from a run of this route.

/// The JSON text of a 256-entry counts array with `hits` as the nonzero
/// entries, built here and never read back from the route.
fn counts_text(hits: &[(usize, u32)]) -> String {
    let mut text = String::from("[");
    for at in 0..256_usize {
        if at > 0 {
            text.push(',');
        }
        let value = hits
            .iter()
            .find(|(index, _)| *index == at)
            .map_or(0, |(_, count)| *count);
        text.push_str(&value.to_string());
    }
    text.push(']');
    text
}

/// The text of the first `"name":number` in `json`, or an error.
fn json_field(json: &str, name: &str) -> Result<String, String> {
    let needle = format!("\"{name}\":");
    let mut from = 0;
    while let Some(found) = json[from..].find(&needle) {
        let start = from + found + needle.len();
        let rest = &json[start..];
        let end = rest
            .find(|character: char| {
                !(character.is_ascii_digit() || character == '-' || character == '.')
            })
            .unwrap_or(rest.len());
        if end > 0 {
            return Ok(rest[..end].to_owned());
        }
        from = start;
    }
    Err(format!("{json} has no {name}"))
}

fn histogrammed(file: &[u8], frame: u32, name: &str) -> Result<String, String> {
    histogram_frame(file, frame).map_err(|refusal| match refusal {
        HistogramRefusal::Walk(error) => format!("{name}: refused with {}", error.code()),
        HistogramRefusal::Colour => format!("{name}: refused histogram-colour"),
        HistogramRefusal::Padding => format!("{name}: refused histogram"),
    })
}

fn histogram_region(
    file: &[u8],
    shape: MeasureShape,
    points: &[ImagePoint],
    name: &str,
) -> Result<String, String> {
    histogram_region_frame(file, 0, shape, points).map_err(|refusal| match refusal {
        HistogramRefusal::Walk(error) => format!("{name}: refused with {}", error.code()),
        HistogramRefusal::Colour => format!("{name}: refused histogram-colour"),
        HistogramRefusal::Padding => format!("{name}: refused histogram"),
    })
}

/// A 1-row unsigned CT frame of `stored`, slope 1 and the given intercept.
/// A CT names the unit HU by the F-210 rule, with or without a Rescale Type.
fn row(stored: &[u16], intercept: &'static str) -> Result<Vec<u8>, String> {
    let columns = u16::try_from(stored.len()).map_err(|_| "too wide".to_owned())?;
    let mut spec = Spec::grid(columns, 1, stored);
    spec.modality = "CT";
    spec.rescale = Some(("1", intercept));
    build(spec)
}

#[test]
fn histogram_image_bins_modality_values() -> Result<(), String> {
    // AC1. A 4 by 1 unsigned frame, stored 20, 40, 40, 80, Rescale Slope 1,
    // Intercept -1000, Rescale Type HU, no padding. PS3.3 C.11.1: each
    // modality value is m * SV + b, giving -980, -960, -960, -920. The span
    // is 60, so the bin width is 60 / 256 = 0.234375 exactly. -980 is bin 0,
    // -960 is 20 / 0.234375 = 85.33 so bin 85, twice, and -920 is the
    // maximum, so the last bin. Binning the stored values would answer min
    // 20, max 80, and binning the drawn display values would fail the width
    // and the counts.
    let file = row(&[20, 40, 40, 80], "-1000")?;
    expect(
        histogrammed(&file, 0, "image"),
        &format!(
            "{{\"shape\":\"image\",\"frame\":0,\"bins\":256,\"counts\":{},\
             \"min\":-980,\"max\":-920,\"width\":0.234375,\"unit\":\"HU\",\"count\":4,\
             \"padding_excluded\":0,\
             \"text\":\"HU, min -980, max -920, bin 0.234375, 4 values\"}}",
            counts_text(&[(0, 1), (85, 2), (255, 1)])
        ),
        "image",
    )
}

#[test]
fn histogram_edge_and_constant_frames() -> Result<(), String> {
    // AC2, case 1. A 3 by 1 frame stored 0, 1, 256, rescale 1 and 0. The
    // modality values are 0, 1, 256, the span 256, and the width exactly 1.
    // The sample 1 sits exactly on the interior edge at 0 + 1 * 1, so it
    // belongs to the higher bin: counts[1] is 1 and counts[0] is 1. An edge
    // rule that sends the boundary sample to the lower bin reads
    // counts[0] = 2, counts[1] = 0. The sample 256 is the maximum, so the
    // last bin. `stats.rs` 233 to 238 and the F-075 rules.
    let edge = row(&[0, 1, 256], "0")?;
    expect(
        histogrammed(&edge, 0, "edge"),
        &format!(
            "{{\"shape\":\"image\",\"frame\":0,\"bins\":256,\"counts\":{},\
             \"min\":0,\"max\":256,\"width\":1,\"unit\":\"HU\",\"count\":3,\
             \"padding_excluded\":0,\
             \"text\":\"HU, min 0, max 256, bin 1, 3 values\"}}",
            counts_text(&[(0, 1), (1, 1), (255, 1)])
        ),
        "edge",
    )?;
    // AC2, case 2. A 2 by 1 frame stored 7, 7. The span is an exact zero, so
    // the width is 0 and equal samples all land in bin 0. A constant frame
    // handled by dividing by the zero width would give a non-finite width or
    // NaN indices, and one placed in the last bin would read counts[255] = 2.
    let constant = row(&[7, 7], "0")?;
    expect(
        histogrammed(&constant, 0, "constant"),
        &format!(
            "{{\"shape\":\"image\",\"frame\":0,\"bins\":256,\"counts\":{},\
             \"min\":7,\"max\":7,\"width\":0,\"unit\":\"HU\",\"count\":2,\
             \"padding_excluded\":0,\
             \"text\":\"HU, min 7, max 7, bin 0, 2 values\"}}",
            counts_text(&[(0, 2)])
        ),
        "constant",
    )
}

#[test]
fn histogram_excludes_padding() -> Result<(), String> {
    // AC3. A 3 by 1 frame stored -1000, 40, 40 with Pixel Padding Value
    // -1000. PS3.3 C.7.5.1.1.2: the padding sample is compared in stored
    // space and has no modality value, so it is excluded and counted. Two
    // samples remain, both 40 with rescale 1 and 0, so min and max are both
    // 40, the span is 0, the width 0, and equal samples all land in bin 0.
    // No count is attributable to -1000: counting padding into the bins
    // would read min -1000 and a nonzero count at -1000's bin.
    let mut spec = Spec::grid(3, 1, &[]);
    spec.pixels = (-1000_i16)
        .to_le_bytes()
        .into_iter()
        .chain(40_i16.to_le_bytes())
        .chain(40_i16.to_le_bytes())
        .collect();
    spec.signed = true;
    spec.modality = "CT";
    spec.rescale = Some(("1", "0"));
    spec.extra.push((
        (0x0028, 0x0120),
        short_le((0x0028, 0x0120), *b"SS", &(-1000_i16).to_le_bytes())?,
    ));
    let file = build(spec)?;
    expect(
        histogrammed(&file, 0, "padding"),
        &format!(
            "{{\"shape\":\"image\",\"frame\":0,\"bins\":256,\"counts\":{},\
             \"min\":40,\"max\":40,\"width\":0,\"unit\":\"HU\",\"count\":2,\
             \"padding_excluded\":1,\
             \"text\":\"HU, min 40, max 40, bin 0, 2 values, 1 padding excluded\"}}",
            counts_text(&[(0, 2)])
        ),
        "padding",
    )?;
    // An all-padding frame answers the route's own refusal, per form. A
    // zero-count histogram would present absence as data.
    let mut all = Spec::grid(2, 1, &[]);
    all.pixels = (-1000_i16)
        .to_le_bytes()
        .into_iter()
        .chain((-1000_i16).to_le_bytes())
        .collect();
    all.signed = true;
    all.modality = "CT";
    all.rescale = Some(("1", "-1024"));
    all.extra.push((
        (0x0028, 0x0120),
        short_le((0x0028, 0x0120), *b"SS", &(-1000_i16).to_le_bytes())?,
    ));
    let all = build(all)?;
    match histogram_frame(&all, 0) {
        Err(HistogramRefusal::Padding) => {}
        Err(HistogramRefusal::Walk(error)) => {
            return Err(format!("all padding: refused with {}", error.code()));
        }
        Err(HistogramRefusal::Colour) => {
            return Err("all padding: refused histogram-colour".to_owned());
        }
        Ok(json) => return Err(format!("all padding: answered {json}")),
    }
    // The same refusals through the route, both forms, by literal body.
    for (name, addr) in both_viewers()? {
        let id = post_file(addr, &all)?;
        let image_form = histogram_ask(addr, &id, "", b"")?;
        if !refused_with(&image_form, "400", "histogram")
            || image_form.1
                != "every sample of this frame is a padding value, so there is no histogram"
        {
            return Err(format!(
                "{name} image form: {} {}",
                image_form.0, image_form.1
            ));
        }
        let region_form = histogram_ask(addr, &id, "rectangle", b"0,0 2,1")?;
        if !refused_with(&region_form, "400", "histogram")
            || region_form.1
                != "every sample of this region is a padding value, so there is no histogram"
        {
            return Err(format!(
                "{name} region form: {} {}",
                region_form.0, region_form.1
            ));
        }
    }
    Ok(())
}

#[test]
fn histogram_region_walks_the_ellipse() -> Result<(), String> {
    // AC4. A 5 by 5 frame, stored value 10 * row + column, rescale 1 and 0.
    // The ellipse mark's page box is (0.5, 0.5) to (4.5, 4.5), so the index
    // box corners are (0, 0) and (4, 4), the centre (2, 2) and the radii 2.
    // F-211's centre rule keeps the 13 contained centres, boundary centres
    // included, the cells with (c - 2)^2 + (r - 2)^2 <= 4: values 2, 11, 12,
    // 13, 20, 21, 22, 23, 24, 31, 32, 33, 42. The span is 40, so the width
    // is 40 / 256 = 0.15625. The value 2 is bin 0 and the value 42 is the
    // maximum, so the last bin. The value 12 sits exactly on the edge of bin
    // 64, so it also exercises the higher-bin rule. A bounding-box walk
    // would include the 12 corner and edge samples the ellipse excludes and
    // read the stored 0 as the minimum, shifting every index. A walk that
    // skips boundary centres drops the four distance-4 samples. A walk in
    // page coordinates without the half-pixel shift moves the ellipse.
    let file = value_grid()?;
    expect(
        histogram_region(
            &file,
            MeasureShape::Ellipse,
            &[at(0.5, 0.5), at(4.5, 4.5)],
            "ellipse",
        ),
        &format!(
            "{{\"shape\":\"ellipse\",\"frame\":0,\"bins\":256,\"counts\":{},\
             \"min\":2,\"max\":42,\"width\":0.15625,\"unit\":\"unspecified\",\"count\":13,\
             \"padding_excluded\":0,\
             \"text\":\"unspecified, min 2, max 42, bin 0.15625, 13 values\"}}",
            counts_text(&[
                (0, 1),
                (57, 1),
                (64, 1),
                (70, 1),
                (115, 1),
                (121, 1),
                (128, 1),
                (134, 1),
                (140, 1),
                (185, 1),
                (192, 1),
                (198, 1),
                (255, 1),
            ])
        ),
        "ellipse",
    )
}

#[test]
fn histogram_region_matches_the_statistics_walk() -> Result<(), String> {
    // AC16. For one ellipse mark on one frame, /histogram's count, min, max
    // and padding_excluded equal /measure's stats fields for the same mark.
    // A histogram walk that diverges from the statistics walk, a second
    // sample rule, shows up as any field disagreeing on the same mark.
    let file = region_grid(None)?;
    let points = [at(0.5, 0.5), at(4.5, 4.5)];
    let json = histogram_region(&file, MeasureShape::Ellipse, &points, "histogram")?;
    let stats = measured(&file, MeasureShape::Ellipse, &points, "measure")?;
    for name in ["count", "padding_excluded", "min", "max"] {
        let left = json_field(&json, name)?;
        let right = json_field(&stats, name)?;
        if left != right {
            return Err(format!("{name}: histogram {left}, measure {right}"));
        }
    }
    Ok(())
}

/// One 8 by 8 RGB frame, two pixels of distinct channel values, so the
/// histogram's colour refusal is its own and is reached before any value
/// fact. Planar Configuration 0, interleaved, is present because PS3.3
/// C.7.6.3.1.3 requires it whenever Samples per Pixel is 3: without it the
/// decode's attribute walk refuses the frame `attribute` before any colour
/// recipe exists, on the histogram route as on every other route.
fn colour_file() -> Result<Vec<u8>, String> {
    let mut pixels = Vec::new();
    for index in 0..64_u16 {
        pixels.push(u8::try_from(index % 8 * 30).map_err(|_| "red channel".to_owned())?);
        pixels.push(u8::try_from((index / 8) * 30).map_err(|_| "green channel".to_owned())?);
        pixels.push(128);
    }
    let mut elements: Vec<((u16, u16), Vec<u8>)> = Vec::new();
    elements.push((
        (0x0008, 0x0016),
        short_le((0x0008, 0x0016), *b"UI", &ui(b"1.2.840.10008.5.1.4.1.1.7"))?,
    ));
    elements.push((
        (0x0008, 0x0060),
        short_le((0x0008, 0x0060), *b"CS", &text_pad("OT"))?,
    ));
    for (tag, value) in [
        ((0x0028, 0x0001), 0_u16),
        ((0x0028, 0x0002), 3),
        ((0x0028, 0x0006), 0),
        ((0x0028, 0x0010), 8),
        ((0x0028, 0x0011), 8),
        ((0x0028, 0x0100), 8),
        ((0x0028, 0x0101), 8),
        ((0x0028, 0x0102), 7),
        ((0x0028, 0x0103), 0),
    ] {
        elements.push((tag, short_le(tag, *b"US", &value.to_le_bytes())?));
    }
    elements.push((
        (0x0028, 0x0004),
        short_le((0x0028, 0x0004), *b"CS", &text_pad("RGB"))?,
    ));
    elements.push((
        (0x7FE0, 0x0010),
        long_le((0x7FE0, 0x0010), *b"OW", &pixels)?,
    ));
    elements.sort_by_key(|(tag, _)| *tag);
    let mut bytes = vec![0_u8; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(file_meta()?);
    for (_, element) in elements {
        bytes.extend(element);
    }
    Ok(bytes)
}

#[test]
fn histogram_refuses_colour_crossing_and_caps() -> Result<(), String> {
    // AC8, the native refusals. A colour frame has no modality-value domain:
    // PS3.3 C.11's chain does not apply to a three-sample frame, so the
    // histogram refuses with its own code, independent of region_extent's
    // refusal, which F-279 removes. A self-crossing freeform is refused by
    // the walk, a zero-radius ellipse by the library's own radii() path, a
    // freeform whose bounding box times its vertices passes the freeform
    // work cap, and a 4097 by 4096 frame's image histogram refuses the walk
    // cap before any sample is read.
    let colour = colour_file()?;
    match histogram_frame(&colour, 0) {
        Err(HistogramRefusal::Colour) => {}
        Err(HistogramRefusal::Walk(error)) => {
            return Err(format!("colour: refused with {}", error.code()));
        }
        Err(HistogramRefusal::Padding) => return Err("colour: refused histogram".to_owned()),
        Ok(json) => return Err(format!("colour: answered {json}")),
    }
    let grid = value_grid()?;
    let eight = [at(0.5, 0.5), at(4.5, 4.5), at(4.5, 0.5), at(0.5, 4.5)];
    match histogram_region_frame(&grid, 0, MeasureShape::Freeform, &eight) {
        Err(HistogramRefusal::Walk(PreviewError::SelfIntersecting)) => {}
        Err(HistogramRefusal::Walk(error)) => {
            return Err(format!("crossing: refused with {}", error.code()));
        }
        Err(HistogramRefusal::Colour) => {
            return Err("crossing: refused histogram-colour".to_owned());
        }
        Err(HistogramRefusal::Padding) => return Err("crossing: refused histogram".to_owned()),
        Ok(json) => return Err(format!("crossing: answered {json}")),
    }
    let flat = [at(2.0, 1.0), at(2.0, 4.0)];
    match histogram_region_frame(&grid, 0, MeasureShape::Ellipse, &flat) {
        Err(HistogramRefusal::Walk(PreviewError::Degenerate)) => {}
        Err(HistogramRefusal::Walk(error)) => {
            return Err(format!("flat ellipse: refused with {}", error.code()));
        }
        Err(HistogramRefusal::Colour) => {
            return Err("flat ellipse: refused histogram-colour".to_owned());
        }
        Err(HistogramRefusal::Padding) => return Err("flat ellipse: refused histogram".to_owned()),
        Ok(json) => return Err(format!("flat ellipse: answered {json}")),
    }
    let wide = build(Spec::grid(260, 260, &vec![0; 260 * 260]))?;
    match histogram_region_frame(&wide, 0, MeasureShape::Freeform, &border_ring(260.0, 3971)) {
        Err(HistogramRefusal::Walk(PreviewError::TooLarge)) => {}
        Err(HistogramRefusal::Walk(error)) => {
            return Err(format!("freeform cap: refused with {}", error.code()));
        }
        Err(HistogramRefusal::Colour) => {
            return Err("freeform cap: refused histogram-colour".to_owned());
        }
        Err(HistogramRefusal::Padding) => return Err("freeform cap: refused histogram".to_owned()),
        Ok(json) => return Err(format!("freeform cap: answered {json}")),
    }
    // The same frame's own image histogram walks: 67600 zero samples, no
    // padding, one value, so every sample lands in bin 0.
    contains(
        &histogrammed(&wide, 0, "wide image")?,
        "\"count\":67600,",
        "wide image",
    )?;
    let big = build(Spec::grid(4097, 4096, &vec![0; 4097 * 4096]))?;
    match histogram_frame(&big, 0) {
        Err(HistogramRefusal::Walk(PreviewError::TooLarge)) => {}
        Err(HistogramRefusal::Walk(error)) => {
            return Err(format!("walk cap: refused with {}", error.code()));
        }
        Err(HistogramRefusal::Colour) => {
            return Err("walk cap: refused histogram-colour".to_owned());
        }
        Err(HistogramRefusal::Padding) => return Err("walk cap: refused histogram".to_owned()),
        Ok(json) => return Err(format!("walk cap: answered {json}")),
    }
    Ok(())
}

/// A two-frame enhanced multiframe, PS3.3 C.7.6.16. Each frame is 2 by 1 and
/// stores 10, 20 with slope 1. The top level carries intercept -1000, the
/// shared functional group carries the same, and each frame's own Pixel
/// Value Transformation Sequence carries intercept 0 or -100, which takes
/// precedence over the shared values.
fn enhanced_two_frames() -> Result<Vec<u8>, String> {
    let rescale = |intercept: &str| -> Result<Vec<u8>, String> {
        item(&concat_bytes(&[
            &short_le((0x0028, 0x1052), *b"DS", &text_pad(intercept))?,
            &short_le((0x0028, 0x1053), *b"DS", &text_pad("1"))?,
        ]))
    };
    let shared = item(&long_le((0x0028, 0x9145), *b"SQ", &rescale("-1000")?)?)?;
    let frame_rescale = |intercept: &str| -> Result<Vec<u8>, String> {
        item(&long_le((0x0028, 0x9145), *b"SQ", &rescale(intercept)?)?)
    };
    let per_frame = concat_bytes(&[&frame_rescale("0")?, &frame_rescale("-100")?]);
    let mut pixels = Vec::new();
    for _ in 0..2 {
        pixels.extend_from_slice(&10_u16.to_le_bytes());
        pixels.extend_from_slice(&20_u16.to_le_bytes());
    }
    let mut data = Vec::new();
    data.extend(short_le(
        (0x0008, 0x0016),
        *b"UI",
        &ui(b"1.2.840.10008.5.1.4.1.1.2"),
    )?);
    data.extend(short_le((0x0008, 0x0060), *b"CS", &text_pad("OT"))?);
    data.extend(short_le((0x0028, 0x0002), *b"US", &1_u16.to_le_bytes())?);
    data.extend(short_le(
        (0x0028, 0x0004),
        *b"CS",
        &text_pad("MONOCHROME2"),
    )?);
    data.extend(short_le((0x0028, 0x0008), *b"IS", &text_pad("2"))?);
    data.extend(short_le((0x0028, 0x0010), *b"US", &1_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0011), *b"US", &2_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0100), *b"US", &16_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0101), *b"US", &16_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0102), *b"US", &15_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0103), *b"US", &0_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x1052), *b"DS", &text_pad("-1000"))?);
    data.extend(short_le((0x0028, 0x1053), *b"DS", &text_pad("1"))?);
    data.extend(long_le((0x5200, 0x9229), *b"SQ", &shared)?);
    data.extend(long_le((0x5200, 0x9230), *b"SQ", &per_frame)?);
    data.extend(long_le((0x7FE0, 0x0010), *b"OW", &pixels)?);
    let mut bytes = vec![0_u8; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(file_meta()?);
    bytes.extend(data);
    Ok(bytes)
}

#[test]
fn histogram_enhanced_per_frame_rescale() -> Result<(), String> {
    // AC14, PS3.3 C.7.6.16. A two-frame enhanced multiframe whose per-frame
    // functional groups carry different Rescale Intercepts. Both frames
    // store 10, 20 with slope 1. Frame 0's own intercept is 0, frame 1's own
    // is -100, and the top-level and shared intercept -1000 never reaches a
    // frame that carries its own. PS3.3 C.11.1: frame 0's modality values
    // are 10 and 20, frame 1's are -90 and -80. Each frame's span is 10, so
    // the width is 10 / 256 = 0.0390625, the minimum is bin 0 and the
    // maximum the last bin. Applying the top-level rescale to frame 1 would
    // read -990 and -980, a minimum off by exactly the intercept difference,
    // the sprint's own defect class.
    let file = enhanced_two_frames()?;
    expect(
        histogrammed(&file, 0, "frame 0"),
        &format!(
            "{{\"shape\":\"image\",\"frame\":0,\"bins\":256,\"counts\":{},\
             \"min\":10,\"max\":20,\"width\":0.0390625,\"unit\":\"unspecified\",\"count\":2,\
             \"padding_excluded\":0,\
             \"text\":\"unspecified, min 10, max 20, bin 0.0390625, 2 values\"}}",
            counts_text(&[(0, 1), (255, 1)])
        ),
        "frame 0",
    )?;
    expect(
        histogrammed(&file, 1, "frame 1"),
        &format!(
            "{{\"shape\":\"image\",\"frame\":1,\"bins\":256,\"counts\":{},\
             \"min\":-90,\"max\":-80,\"width\":0.0390625,\"unit\":\"unspecified\",\"count\":2,\
             \"padding_excluded\":0,\
             \"text\":\"unspecified, min -90, max -80, bin 0.0390625, 2 values\"}}",
            counts_text(&[(0, 1), (255, 1)])
        ),
        "frame 1",
    )
}

#[test]
fn histogram_monochrome1_counts_the_modality_values() -> Result<(), String> {
    // AC15. A MONOCHROME1 frame with the same stored values, slope and
    // intercept as the MONOCHROME2 case above has a counts array equal to
    // that case's, element for element, and the same min, max and unit.
    // PS3.3 C.7.6.3.1.2 makes MONOCHROME1 the inverted presentation of the
    // same modality values, and PS3.3 C.11.1's stage 1 runs before any
    // presentation, so the histogram over modality values cannot change.
    // Binning presentation values would invert the counts or negate the
    // bins.
    let mono2 = row(&[20, 40, 40, 80], "-1000")?;
    let mut spec = Spec::grid(4, 1, &[]);
    spec.pixels = [20_u16, 40, 40, 80]
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    spec.modality = "CT";
    spec.photometric = "MONOCHROME1";
    spec.rescale = Some(("1", "-1000"));
    let mono1 = build(spec)?;
    expect(
        histogrammed(&mono1, 0, "MONOCHROME1"),
        &histogrammed(&mono2, 0, "MONOCHROME2")?,
        "MONOCHROME1",
    )
}

fn histogram_request(head: &str, body: &[u8]) -> Vec<u8> {
    let mut request = format!(
        "POST /histogram HTTP/1.1\r\nHost: 127.0.0.1\r\n{head}Content-Length: {len}\r\n\r\n",
        len = body.len()
    )
    .into_bytes();
    request.extend_from_slice(body);
    request
}

/// One `/histogram` ask with frame 0: an empty shape is the image form, and
/// a named shape is the region form with the point list as the body.
fn histogram_ask(
    addr: SocketAddr,
    id: &str,
    shape: &str,
    body: &[u8],
) -> Result<(String, String), String> {
    let head = if shape.is_empty() {
        format!("X-Ocelli-File: {id}\r\nX-Ocelli-Frame: 0\r\n")
    } else {
        format!("X-Ocelli-File: {id}\r\nX-Ocelli-Frame: 0\r\nX-Ocelli-Shape: {shape}\r\n")
    };
    split_http(&exchange(addr, &histogram_request(&head, body))?)
}

#[test]
fn histogram_route_refusals() -> Result<(), String> {
    // AC10. The route validates the form before any decode: no id, a line
    // shape token, an unknown token, an unusable point list, an image form
    // with a body, a frame outside Number of Frames, and a declared body
    // over the point cap are all refused before a sample is read. A route
    // that decoded before validating the shape token would waste a decode
    // per malformed ask.
    let file = synthetic()?;
    for (name, addr) in both_viewers()? {
        let id = post_file(addr, &file)?;
        let no_id = split_http(&exchange(
            addr,
            &histogram_request("X-Ocelli-Frame: 0\r\n", b""),
        )?)?;
        if !refused_with(&no_id, "400", "header")
            || no_id.1 != "a histogram request names a file id"
        {
            return Err(format!("{name} no id: {} {}", no_id.0, no_id.1));
        }
        let line = histogram_ask(addr, &id, "length", b"10,10 14,14")?;
        if !refused_with(&line, "400", "header")
            || line.1 != "a histogram request names a region shape"
        {
            return Err(format!("{name} line shape: {} {}", line.0, line.1));
        }
        let circle = histogram_ask(addr, &id, "circle", b"")?;
        if !refused_with(&circle, "400", "header")
            || circle.1 != "a histogram request names a region shape"
        {
            return Err(format!("{name} unknown shape: {} {}", circle.0, circle.1));
        }
        let body = histogram_ask(addr, &id, "", b"1,1 2,2")?;
        if !refused_with(&body, "400", "header")
            || body.1 != "a file id and a body cannot be sent together"
        {
            return Err(format!("{name} with a body: {} {}", body.0, body.1));
        }
        for (case, shape, points) in [
            ("one pair for a rectangle", "rectangle", &b"1,1"[..]),
            ("an empty region body", "rectangle", &b""[..]),
            ("not numbers", "ellipse", &b"a,b c,d"[..]),
        ] {
            let points = histogram_ask(addr, &id, shape, points)?;
            if !refused_with(&points, "400", "points") || points.1 != "the point list is not usable"
            {
                return Err(format!("{name} {case}: {} {}", points.0, points.1));
            }
        }
        let head = format!("X-Ocelli-File: {id}\r\nX-Ocelli-Frame: 9\r\n");
        let frame = split_http(&exchange(addr, &histogram_request(&head, b""))?)?;
        if !refused_with(&frame, "400", "frame") {
            return Err(format!("{name} frame 9: {}", frame.0));
        }
        // A declared body over the point cap is refused before it is read.
        let head = format!(
            "POST /histogram HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Ocelli-File: {id}\r\nX-Ocelli-Frame: 0\r\nContent-Length: {len}\r\n\r\n",
            len = 256 * 1024 + 1
        );
        let long = split_http(&exchange(addr, head.as_bytes())?)?;
        if !refused_with(&long, "400", "points") {
            return Err(format!("{name} a long body was read: {}", long.0));
        }
        // A colour frame at the route answers its own code and sentence.
        let colour = colour_file()?;
        let colour_id = post_file(addr, &colour)?;
        let colour = histogram_ask(addr, &colour_id, "", b"")?;
        if !refused_with(&colour, "400", "histogram-colour")
            || colour.1 != "a colour frame has no modality histogram"
        {
            return Err(format!("{name} colour: {} {}", colour.0, colour.1));
        }
        // The control: the image form answers 256 bins.
        let good = histogram_ask(addr, &id, "", b"")?;
        if !good.0.starts_with("HTTP/1.1 200 ") || !good.1.contains("\"bins\":256") {
            return Err(format!("{name} control: {} {}", good.0, good.1));
        }
    }
    Ok(())
}

/// One SQ item of `content`, the shape the enhanced builder nests.
fn item(content: &[u8]) -> Result<Vec<u8>, String> {
    let length = u32::try_from(content.len()).map_err(|_| "item length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0xFFFE_u16.to_le_bytes());
    bytes.extend_from_slice(&0xE000_u16.to_le_bytes());
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(content);
    Ok(bytes)
}

fn concat_bytes(parts: &[&[u8]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for part in parts {
        bytes.extend_from_slice(part);
    }
    bytes
}

// ---------------------------------------------------------------------------
// F-263 phase 1. Every gold below is hand-computed from the design plan's
// transcribed rules and the DICOM sections each test names, never from a
// run of this route.

/// The P1-AC1 fixture. 112 columns by 64 rows, stored `512 + row`, slope 2
/// and intercept -1024, so the modality value of row `r` is
/// `2 * (512 + r) - 1024 = 2 * r`, PS3.3 C.11.1. Pixel Spacing "0.5\1.0",
/// the row spacing 0.5 first and the column spacing 1.0 second, PS3.3
/// 10.7.1.3 through C.7.6.2. No padding value is stored, C.7.5.1.1.2.
fn circle_fixture() -> Result<Vec<u8>, String> {
    let mut pixels = Vec::new();
    for row in 0..64_u16 {
        for _column in 0..112_u16 {
            pixels.push(512 + row);
        }
    }
    let mut spec = Spec::grid(112, 64, &pixels);
    spec.rescale = Some(("2", "-1024"));
    spec.text(PIXEL_SPACING, *b"DS", "0.5\\1.0")?;
    build(spec)
}

/// An uncalibrated plain grid, no spacing and identity rescale.
fn plain_grid(columns: u16, rows: u16) -> Result<Vec<u8>, String> {
    let pixels = vec![0_u16; usize::from(columns) * usize::from(rows)];
    build(Spec::grid(columns, rows, &pixels))
}

/// The flat livewire frame: 64 by 40 of one stored value, so the frame is
/// flat and `gmax` is 0.
fn flat_livewire_fixture() -> Result<Vec<u8>, String> {
    plain_grid(64, 40)
}

/// The P1-AC4 step edge: 6 by 6, stored 1 when `x + y >= 5` and 0 before,
/// identity rescale, no spacing, so the modality grey is the stored value
/// against the request's bounds.
fn step_edge_fixture() -> Result<Vec<u8>, String> {
    let mut pixels = Vec::new();
    for row in 0..6_u16 {
        for column in 0..6_u16 {
            pixels.push(if column + row >= 5 { 1 } else { 0 });
        }
    }
    build(Spec::grid(6, 6, &pixels))
}

/// One flat point array from a reply, the page pixels of the ring.
fn ring_points(json: &str, field: &str) -> Result<Vec<(f64, f64)>, String> {
    let marker = format!("\"{field}\":[");
    let start = json
        .find(&marker)
        .ok_or_else(|| format!("{json} has no {marker}"))?
        + marker.len();
    let end = json[start..]
        .find(']')
        .ok_or_else(|| format!("{json} has no closing ]"))?
        + start;
    let mut points = Vec::new();
    let mut numbers = json[start..end].split(',');
    while let (Some(x), Some(y)) = (numbers.next(), numbers.next()) {
        let x = x.parse::<f64>().map_err(|error| format!("{x}: {error}"))?;
        let y = y.parse::<f64>().map_err(|error| format!("{y}: {error}"))?;
        points.push((x, y));
    }
    if numbers.next().is_some() {
        return Err(format!("{json} has an odd {field}"));
    }
    Ok(points)
}

fn spline_measured(
    file: &[u8],
    kind: SplineType,
    points: &[ImagePoint],
    name: &str,
) -> Result<String, String> {
    let body = SplineBody {
        kind,
        points: points.to_vec(),
    };
    spline_frame(file, 0, &body).map_err(|error| format!("{name}: refused with {}", error.code()))
}

fn livewire_measured(file: &[u8], body: &str, name: &str) -> Result<String, String> {
    let parsed = parse_livewire_body(body.as_bytes())
        .ok_or_else(|| format!("{name}: the body {body} does not parse"))?;
    livewire_frame(file, 0, &parsed)
        .map_err(|refusal| format!("{name}: refused with {}", refusal.code()))
}

#[test]
fn measure_circle_world_radius_on_anisotropic_spacing() -> Result<(), String> {
    // P1-AC1. Centre (100, 50), rim (103, 50) are index (99.5, 49.5) and
    // (102.5, 49.5). The millimetre points are (99.5, 24.75) and
    // (102.5, 24.75), so the world radius is 3.0 mm and the area
    // PI * 9 = 28.274333882308138 mm2. The index-space walk is the
    // ellipse rx = 3.0 / 1.0 = 3.0, ry = 3.0 / 0.5 = 6.0 about
    // (99.5, 49.5), which holds exactly 56 sample centres, per row
    // 2, 4, 4, 6, 6, 6, 6, 6, 6, 4, 4, 2 for rows 44 to 55, hand counted.
    // The rows carry the modality values 2 * r, 88 to 110, so the mean is
    // 99.0 and the population SD is sqrt(243/7) = 5.8918830363717944, the
    // variance being the exact 550800/56 - 9801 = 243/7. A pixel circle
    // with rx = ry = 3 holds 32 samples and fails the count, the SD, the
    // minimum and the maximum; the mean is not a discriminator, both
    // shapes being symmetric about the same centre row.
    let file = circle_fixture()?;
    let json = measured(
        &file,
        MeasureShape::Circle,
        &[at(100.0, 50.0), at(103.0, 50.0)],
        "circle",
    )?;
    contains(&json, "\"shape\":\"circle\"", "circle shape")?;
    // The calibration numbers are the Pixel Spacing DS pair "0.5\1.0"
    // itself, P1-AC1 with PS3.3 10.7.1.3, row 0.5 then column 1.0. The
    // reply's number grammar is the writer's f64 Display, the path that
    // renders this fixture's own pinned "radius":{"value":3} from the
    // f64 3.0 and the draw "rx":3,"ry":6 from 3.0 and 6.0, so an
    // integral value writes with no fractional part and column 1.0
    // writes as 1. The same grammar is pinned by the passing
    // SYNTHETIC_RECTANGLE reply, "mean":370 and "sd":330 from 370.0 and
    // 330.0, and forcing ".0" here would move every one of those golds.
    contains(
        &json,
        "\"calibration\":{\"source\":\"pixel-spacing\",\"row_mm\":0.5,\"column_mm\":1}",
        "circle calibration",
    )?;
    contains(
        &json,
        "\"radius\":{\"value\":3,\"unit\":\"mm\",\"text\":\"3.0 mm\"}",
        "circle radius",
    )?;
    contains(
        &json,
        "\"area\":{\"value\":28.274333882308138,\"unit\":\"mm²\",\"text\":\"28.27 mm²\"}",
        "circle area",
    )?;
    contains(&json, "\"stats\":{\"count\":56,", "circle count")?;
    contains(&json, "\"mean\":99,", "circle mean")?;
    contains(&json, "\"sd\":5.891883036371794", "circle SD")?;
    contains(&json, "\"min\":88,\"max\":110", "circle extremes")?;
    // The page draws the index-space ellipse in page pixels: centre
    // (99.5, 49.5) is page (100, 50), rx 3 and ry 6.
    contains(
        &json,
        "\"draw\":{\"kind\":\"ellipse\",\"cx\":100,\"cy\":50,\"rx\":3,\"ry\":6}",
        "circle draw",
    )
}

#[test]
fn measure_height_is_the_row_span() -> Result<(), String> {
    // P1-AC2. (100, 40) to (100, 44) spans 4 rows of 0.5 mm, 2.0 mm. The
    // diagonal pair (100, 40) to (104, 44) spans the same 4 rows, so it
    // still answers 2.0 mm and not the length tool's
    // hypot(4 * 0.5, 4 * 1.0) = 4.47213595499958 mm, and not the column
    // span, and not the reference's own 0 for a vertical height on an
    // axial image, HeightTool.js 329 to 335.
    let file = circle_fixture()?;
    for (name, points) in [
        ("vertical", [at(100.0, 40.0), at(100.0, 44.0)]),
        ("diagonal", [at(100.0, 40.0), at(104.0, 44.0)]),
    ] {
        let json = measured(&file, MeasureShape::Height, &points, name)?;
        contains(
            &json,
            "\"height\":{\"value\":2,\"unit\":\"mm\",\"text\":\"2.0 mm\"}",
            name,
        )?;
    }
    Ok(())
}

#[test]
fn measure_spline_catmull_rom_square() -> Result<(), String> {
    // P1-AC3. The closed Catmull-Rom ring through the square, 21 chords
    // per curve segment, has 84 vertices and the shoelace area
    // 79671100/583443 = 136.55335654039897, against the exact 410/3 the
    // bulge integral 55/6 per edge gives. The control points are page
    // points, so the ring is the index square shifted by half a pixel,
    // which no area or vertex count changes.
    let file = plain_grid(16, 16)?;
    let json = spline_measured(
        &file,
        SplineType::CatmullRom,
        &[at(0.0, 0.0), at(10.0, 0.0), at(10.0, 10.0), at(0.0, 10.0)],
        "catmullrom",
    )?;
    contains(
        &json,
        "\"area\":{\"value\":136.5533565403989",
        "catmullrom area",
    )?;
    let ring = ring_points(&json, "ring")?;
    assert_eq!(ring.len(), 84, "21 chords per segment, 4 segments");
    // The ring's first vertex is the first control point exactly.
    assert_eq!(ring.first(), Some(&(0.0, 0.0)), "the ring's first vertex");
    Ok(())
}

#[test]
fn measure_spline_linear_bspline_cardinal() -> Result<(), String> {
    // P1-AC10, P1-AC11 and P1-AC12 on the square. Linear is the control
    // polygon itself, area exactly 100 and 4 vertices, exempt from the
    // 21-chord rule because LinearSpline.js fixes resolution 0. The
    // closed BSpline is 118523200/1750329 = 67.71481247239805 at 84
    // vertices, and the Cardinal at scale 1.0 is 220300/1323 =
    // 166.51549508692366, both recomputed by exact rational arithmetic in
    // the plan.
    let file = plain_grid(16, 16)?;
    let square = [at(0.0, 0.0), at(10.0, 0.0), at(10.0, 10.0), at(0.0, 10.0)];
    let linear = spline_measured(&file, SplineType::Linear, &square, "linear")?;
    contains(&linear, "\"value\":100,", "linear area")?;
    assert_eq!(ring_points(&linear, "ring")?.len(), 4, "linear vertices");
    let bspline = spline_measured(&file, SplineType::BSpline, &square, "bspline")?;
    contains(&bspline, "\"value\":67.7148124723980", "bspline area")?;
    assert_eq!(ring_points(&bspline, "ring")?.len(), 84, "bspline vertices");
    let cardinal = spline_measured(&file, SplineType::Cardinal(1.0), &square, "cardinal")?;
    contains(&cardinal, "\"value\":166.515495086923", "cardinal area")?;
    assert_eq!(
        ring_points(&cardinal, "ring")?.len(),
        84,
        "cardinal vertices"
    );
    Ok(())
}

#[test]
fn livewire_flat_frame_answers_the_geometric_shortest_path() -> Result<(), String> {
    // P1-AC4, the flat frame. The window centre 40 and width 400 under
    // LINEAR bound the grey at -160 and 239, so the constant stored value
    // normalises to one flat grey and gmax is 0: the named `gmax == 0`
    // rule makes the gradient term 1 and the search still answers. The
    // preview pointer is never snapped, so the path from (10,10) to
    // (50,30) takes all 20 diagonals and 20 axis steps: exactly 41 points
    // and geometric length 20*sqrt(2) + 20 = 48.284271247461902, the
    // per-step costs being 0.8073892492435488 on an axis step and
    // 0.9333333333333333 on a diagonal step, the direction term 2/3 on
    // the zero unit gradient of a flat frame.
    let file = flat_livewire_fixture()?;
    let json = livewire_measured(&file, "40,400,LINEAR preview 10,10 50,30", "flat")?;
    let points = ring_points(&json, "points")?;
    assert_eq!(points.len(), 41, "41 points");
    assert_eq!(
        points.first(),
        Some(&(10.5, 10.5)),
        "the start cell's page point"
    );
    assert_eq!(
        points.get(40),
        Some(&(50.5, 30.5)),
        "the pointer cell's page point"
    );
    let mut length = 0.0;
    for (start, end) in points.iter().zip(points.iter().skip(1)) {
        length += ((end.0 - start.0).powi(2) + (end.1 - start.1).powi(2)).sqrt();
    }
    assert!((length - 48.2842712474619).abs() < 1e-9, "length {length}");
    // The reply names its own normalisation bounds, P1-AC15's two bounds,
    // and the frame's maximum gradient magnitude, which D1 pins at 0 on
    // this flat frame.
    contains(
        &json,
        "\"window\":{\"lower\":-160,\"upper\":239,\"gmax\":0}",
        "flat bounds",
    )
}

#[test]
fn livewire_step_edge_rides_the_boundary() -> Result<(), String> {
    // P1-AC4, the step edge. The window centre 1 and width 2 under LINEAR
    // bound the grey at 0 and 1, so the grey is the stored value. The
    // frame's gmax is sqrt(2) = 1.4142135623730951 at the cells with
    // x + y = 4, whose gradient cost is 0, so the cheap route from (0,5)
    // to (5,0) rides that anti-diagonal edge, total cost 2.5533333333333332
    // against 4.2 for the straight x + y = 5 route, hand run
    // of the transcribed cost. The preview pointer is unsnapped, so the
    // searched path is the seven-cell ride with its four diagonal steps,
    // which a 4-connected search cannot take.
    let file = step_edge_fixture()?;
    let json = livewire_measured(&file, "1,2,LINEAR preview 0,5 5,0", "edge")?;
    let points = ring_points(&json, "points")?;
    // D1 pins the route's gmax against the reference's own frame maximum,
    // the same sqrt(2) the ride's cost working above uses.
    contains(
        &json,
        "\"gmax\":1.4142135623730951",
        "the step edge's frame maximum",
    )?;
    let expected = [
        (0.5, 5.5),
        (0.5, 4.5),
        (1.5, 3.5),
        (2.5, 2.5),
        (3.5, 1.5),
        (4.5, 0.5),
        (5.5, 0.5),
    ];
    assert_eq!(points.len(), expected.len(), "the boundary ride");
    for (got, want) in points.iter().zip(expected) {
        assert_eq!(*got, want, "the boundary route");
    }
    // The same request in path mode snaps the click: the settled field
    // from (0,5) makes the cell (4,0) score 0.8 * cost(4,0) + 0.2 * 0.5 =
    // 0.8 * cost(4,0) + 0.1 against the initial minimum
    // 0.8 * cost(5,0) = 0.8 * cost(4,0) + 0.8 * 0.485, the last step's
    // gradient term riding the (5,0) copy of (4,0)'s edge gradient at
    // cost 0, its laplace term 0.43 and its direction term 0.5, so
    // the click at (5,0) snaps to (4,0), one step short, the reference's
    // own findMinNearby answer.
    let clicked = livewire_measured(&file, "1,2,LINEAR path 0,5 5,0", "edge click")?;
    let anchors = ring_points(&clicked, "anchors")?;
    assert_eq!(anchors.len(), 2, "the start and the snapped click");
    assert_eq!(anchors.get(1), Some(&(4.5, 0.5)), "the snapped click");
    Ok(())
}

#[test]
fn livewire_path_mode_ends_at_the_snapped_last_anchor() -> Result<(), String> {
    // P1-AC16, D8. The closing control the review prescribes: a path-mode
    // request whose searched route rides the edge and whose closing would
    // bend around it. The first segment rides the x + y = 4 edge to the
    // snapped (4,0), the hand run of the ride test above. The second click
    // (5,2) snaps to (4,1): against the settled field from (4,0) it scores
    // 0.8 * 0.7890559159102155 + 0.2 * 0 = 0.6312447327281725, the click's
    // Manhattan distance 2 spending the whole distance term, against the
    // initial minimum 0.8 * 1.7040559159102155 = 1.3632447327281725, and
    // its route is the one direct step, so the concatenated ring visits no
    // cell twice and the completed measurement answers. The searched
    // closing from (4,1) to (0,5) would ride back along the edge through
    // (3,1) (2,2) (1,3) (0,4) at cost 2.05, so the assertion that no cell
    // follows the last anchor is the closing rule itself: the closing chord
    // is the straight one the page draws, never a searched segment.
    let file = step_edge_fixture()?;
    let json = livewire_measured(&file, "1,2,LINEAR path 0,5 5,0 5,2", "edge close")?;
    let points = ring_points(&json, "points")?;
    let expected = [
        (0.5, 5.5),
        (0.5, 4.5),
        (1.5, 3.5),
        (2.5, 2.5),
        (3.5, 1.5),
        (4.5, 0.5),
        (4.5, 1.5),
    ];
    assert_eq!(
        points.len(),
        expected.len(),
        "the two searched segments, the second's first cell not repeated"
    );
    for (got, want) in points.iter().zip(expected) {
        assert_eq!(*got, want, "the concatenated path");
    }
    // The clean ring is measured like a freeform and the completed
    // measurement answers, the plan's own refusal check on the retraced
    // ring living in the test below.
    contains(&json, "\"area\":", "the clean ring is measured")?;
    let anchors = ring_points(&json, "anchors")?;
    assert_eq!(anchors.len(), 3, "the start and the two snapped clicks");
    assert_eq!(
        anchors.get(2),
        points.last(),
        "no cell follows the last anchor"
    );
    Ok(())
}

#[test]
fn livewire_retraced_edge_ring_is_refused() -> Result<(), String> {
    // The anchors the first cut of the closing control chose, (0,5), (5,0)
    // and (5,5), with the hand run that showed why they cannot pin a reply.
    // The first segment rides the edge to the snapped (4,0) and the second
    // search settles from (4,0) over the whole 6 by 6 window, the click
    // (5,5) snapping to (4,4) at score 0.8 * 2.4066666666666663 + 0.2 * 0
    // = 1.9253333333333331 against the initial minimum 0.8 * 3.34 = 2.672,
    // its route (4,0) (3,1) (2,2) (3,3) (4,4) riding back along the edge.
    // The concatenation therefore visits (3,1) and (2,2) twice, the closed
    // ring touches itself at the repeated vertices, and the plan refuses
    // the completed request on its own words: the completed path is
    // measured like a freeform (plan 887) and a crossing outline leaves no
    // mark with the named sentence (plan 1212). The route hand run was
    // never wrong, the expectation of a reply was, so the fixture side
    // moved and the refusal is the pinned outcome.
    let file = step_edge_fixture()?;
    let parsed =
        parse_livewire_body(b"1,2,LINEAR path 0,5 5,0 5,5").ok_or("the retraced body parses")?;
    match livewire_frame(&file, 0, &parsed) {
        Err(refusal) => {
            assert_eq!(refusal.code(), "self-intersecting", "the crossing refusal");
            assert!(
                refusal.sentence().contains("crosses itself"),
                "names the crossing",
            );
        }
        Ok(json) => return Err(format!("the retraced ring answered {json}")),
    }
    Ok(())
}

#[test]
fn livewire_window_bounds_zero_span_and_sigmoid() -> Result<(), String> {
    // P1-AC15. LINEAR centre 40 width 400 bounds the grey at
    // 40 - 0.5 - 199.5 = -160 and 40 - 0.5 + 199.5 = 239; the rejected
    // normalisation with c -+ w/2 would answer -160 and 240, the
    // LINEAR_EXACT rule. LINEAR_EXACT itself answers c -+ w/2. LINEAR
    // centre 40 width 1 gives the zero span 39.5 to 39.5, evaluated
    // before the division with the lower bound included, so the modality
    // values 39, 39.5 and 40 answer 0, 0 and 1, and the request at that
    // width succeeds with no NaN grey.
    let file = flat_livewire_fixture()?;
    let linear = livewire_measured(&file, "40,400,LINEAR preview 10,10 50,30", "linear")?;
    contains(&linear, "\"lower\":-160,\"upper\":239", "linear bounds")?;
    let exact = livewire_measured(&file, "40,400,LINEAR_EXACT preview 10,10 50,30", "exact")?;
    contains(&exact, "\"lower\":-160,\"upper\":240", "exact bounds")?;
    let zero = livewire_measured(&file, "40,1,LINEAR preview 10,10 50,30", "zero span")?;
    contains(&zero, "\"lower\":39.5,\"upper\":39.5", "zero span bounds")?;
    // P1-AC17. SIGMOID refuses by name before any search, and the same
    // request under LINEAR succeeds.
    let parsed = parse_livewire_body(b"40,400,SIGMOID preview 10,10 50,30")
        .ok_or("the sigmoid body parses")?;
    match livewire_frame(&file, 0, &parsed) {
        Err(refusal) => {
            assert_eq!(refusal.code(), "livewire-sigmoid");
            assert!(refusal.sentence().contains("SIGMOID"), "names SIGMOID");
        }
        Ok(json) => return Err(format!("sigmoid answered {json}")),
    }
    Ok(())
}

#[test]
fn livewire_search_errors_name_the_frame_not_the_cap() -> Result<(), String> {
    // Review S1's mapping, pass 2 N2. The body parse filters the centre
    // and width to finite values, so the grey is made non-finite by the
    // bounds arithmetic itself: LINEAR centre -1.79e308 with width
    // 1.79e308 gives lower = shifted - half = -1.79e308 - 8.95e307,
    // which overflows f64 to -inf, and upper = -8.95e307, finite, so the
    // zero-span rule does not fire and every normalised grey is
    // (value - -inf) / (upper - -inf) = inf / inf = NaN. frame_gmax
    // still answers 0.0, each NaN magnitude failing its `> gmax`
    // comparison, so the refusal is livewire_costs' own non-finite-grey
    // check, GeomError::Frame, which the route maps to
    // Preview(Attribute), code "attribute", and never to the window cap
    // the route's own pre-search check already answers for. The
    // mapping's Degenerate arm cannot be driven through this route: the
    // window is the anchors' own bounding box grown by 32 and clamped to
    // the frame, so no anchor cell can sit outside it, and that arm is
    // pinned at its seam, crates/ocelli-geom/tests/livewire.rs.
    let file = flat_livewire_fixture()?;
    let parsed = parse_livewire_body(b"-1.79e308,1.79e308,LINEAR preview 10,10 50,30")
        .ok_or("the overflow body parses, both numbers finite")?;
    match livewire_frame(&file, 0, &parsed) {
        Err(refusal) => {
            assert_eq!(refusal.code(), "attribute", "the Frame arm, not the cap");
            assert!(
                !refusal.sentence().contains("128 MiB"),
                "the cap sentence is not blamed",
            );
        }
        Ok(json) => return Err(format!("the NaN grey search answered {json}")),
    }
    Ok(())
}

#[test]
fn the_new_region_shapes_stay_out_of_the_histogram() -> Result<(), String> {
    // N9. Circle, spline and livewire share the factored sample walk only;
    // they do not join F-248's /histogram region form.
    let file = plain_grid(16, 16)?;
    for (name, shape, points) in [
        (
            "circle",
            MeasureShape::Circle,
            vec![at(2.0, 2.0), at(4.0, 2.0)],
        ),
        (
            "spline",
            MeasureShape::Spline,
            vec![at(1.0, 1.0), at(5.0, 1.0), at(5.0, 5.0)],
        ),
        (
            "livewire",
            MeasureShape::Livewire,
            vec![at(1.0, 1.0), at(5.0, 5.0)],
        ),
    ] {
        match histogram_region_frame(&file, 0, shape, &points) {
            Err(HistogramRefusal::Walk(PreviewError::Degenerate)) => {}
            other => return Err(format!("{name}: answered {other:?}")),
        }
    }
    Ok(())
}
