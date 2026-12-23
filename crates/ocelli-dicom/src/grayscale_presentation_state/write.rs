use dicom_core::PrimitiveValue;

use super::{
    Error, GSPS_SOP_CLASS, GrayscalePresentationState, ImageReference, MAX_GRAPHICS, MAX_POINTS,
    MAX_TEXT_BYTES, Object, PresentationArea, PresentationGraphic, PresentationLutShape,
    PresentationTarget, REFERENCED_IMAGE, REFERENCED_SERIES, SERIES_UID, STUDY_UID, Tag, VR,
    annotations, area, lut,
};
use crate::documents::{date_ok, format_ds, identity_time_ok, part10, seq, study_identity, text};
use crate::{StudyIdentity, dicom_uid};

/// One bounded GSPS document over a selected grayscale frame.
pub struct GspsWriteRequest<'a> {
    pub source: PresentationTarget<'a>,
    pub study_identity: &'a StudyIdentity,
    pub output_series: &'a str,
    pub output_instance: &'a str,
    pub date: &'a str,
    pub time: &'a str,
    pub area: PresentationArea,
    /// Vertical and horizontal relative pixel extents, respectively.
    pub pixel_aspect_ratio: [i32; 2],
    /// Modality rescale slope and intercept.
    pub rescale: [f32; 2],
    /// Window center and width, in modality units.
    pub window: [f32; 2],
    pub function: super::VoiFunction,
    /// Explicit presentation polarity, including any source polarity.
    pub polarity: PresentationLutShape,
    pub graphics: &'a [PresentationGraphic],
}

/// Write the single-image GSPS subset as Explicit VR Little Endian Part 10.
///
/// # Errors
/// Refuses invalid references, dates, transforms, geometry and graphics.
pub fn write_grayscale_presentation_state(
    request: &GspsWriteRequest<'_>,
) -> Result<Vec<u8>, Error> {
    let source = request.source;
    let identifiers = [source.study, source.series, source.class, source.instance];
    let output_uid_ok = |uid: &str| {
        dicom_uid(uid)
            && uid != "1.2.840.10008"
            && !uid.starts_with("1.2.840.10008.")
            && !identifiers.contains(&uid)
    };
    if identifiers.into_iter().any(|value| !dicom_uid(value))
        || !output_uid_ok(request.output_series)
        || !output_uid_ok(request.output_instance)
        || request.output_instance == request.output_series
        || request.date.is_empty()
        || request.time.is_empty()
        || !date_ok(request.date)
        || !identity_time_ok(request.time)
        || source.frame >= source.frames
    {
        return Err(Error::Reference);
    }
    let frame = (source.frames > 1).then_some(source.frame + 1);
    if frame.is_some_and(|value| i32::try_from(value).is_err()) {
        return Err(Error::Reference);
    }
    let primary = ImageReference {
        class: source.class.to_owned(),
        instance: source.instance.to_owned(),
        frame,
    };
    let mut reference = vec![
        text(Tag(0x0008, 0x1150), VR::UI, source.class),
        text(Tag(0x0008, 0x1155), VR::UI, source.instance),
    ];
    if let Some(frame) = frame {
        reference.push(text(Tag(0x0008, 0x1160), VR::IS, &frame.to_string()));
    }

    let mut entries = study_identity(request.study_identity).ok_or(Error::Reference)?;
    entries.extend([
        text(Tag(0x0008, 0x0016), VR::UI, GSPS_SOP_CLASS),
        text(Tag(0x0008, 0x0018), VR::UI, request.output_instance),
        text(Tag(0x0008, 0x0060), VR::CS, "PR"),
        text(Tag(0x0008, 0x0070), VR::LO, "Ocelli"),
        text(STUDY_UID, VR::UI, source.study),
        text(SERIES_UID, VR::UI, request.output_series),
        text(Tag(0x0020, 0x0011), VR::IS, "1"),
        text(Tag(0x0020, 0x0013), VR::IS, "1"),
        text(Tag(0x0070, 0x0080), VR::CS, "OCELLI_GSPS"),
        text(Tag(0x0070, 0x0081), VR::LO, ""),
        text(Tag(0x0070, 0x0082), VR::DA, request.date),
        text(Tag(0x0070, 0x0083), VR::TM, request.time),
        text(Tag(0x0070, 0x0084), VR::PN, ""),
        seq(
            REFERENCED_SERIES,
            vec![Object::from_element_iter([
                text(SERIES_UID, VR::UI, source.series),
                seq(REFERENCED_IMAGE, vec![Object::from_element_iter(reference)]),
            ])],
        ),
        display_area(request)?,
    ]);
    entries.extend(transform(request)?);
    if !request.graphics.is_empty() {
        entries.extend(write_annotations(request.graphics)?);
    }

    let object = Object::from_element_iter(entries);
    let (area, pixel_aspect_ratio) = area(&object, &primary)?;
    let checked = GrayscalePresentationState {
        study: source.study.to_owned(),
        series: source.series.to_owned(),
        reference: primary.clone(),
        area,
        pixel_aspect_ratio,
        chain: lut(&object, &primary)?,
        graphics: annotations(&object, &primary, true)?,
    };
    checked.select(source)?;
    part10(object, GSPS_SOP_CLASS, request.output_instance).ok_or(Error::Syntax)
}

fn display_area(request: &GspsWriteRequest<'_>) -> Result<super::InMemElement, Error> {
    let PresentationArea {
        column,
        row,
        columns,
        rows,
        spacing,
    } = request.area;
    let [vertical, horizontal] = request.pixel_aspect_ratio;
    let expected = f64::from(vertical) / f64::from(horizontal);
    let actual = spacing[0] / spacing[1];
    if columns == 0
        || rows == 0
        || vertical <= 0
        || horizontal <= 0
        || spacing
            .into_iter()
            .any(|value| !value.is_finite() || value <= 0.)
        || !actual.is_finite()
        || (expected - actual).abs() > f64::EPSILON * expected.max(actual) * 4.
    {
        return Err(Error::DisplayArea);
    }
    let coord = |tag, x, y| {
        super::InMemElement::new(Tag(0x0070, tag), VR::SL, PrimitiveValue::I32([x, y].into()))
    };
    Ok(seq(
        Tag(0x0070, 0x005a),
        vec![Object::from_element_iter([
            coord(0x0052, i32::from(column) + 1, i32::from(row) + 1),
            coord(
                0x0053,
                i32::from(column) + i32::from(columns),
                i32::from(row) + i32::from(rows),
            ),
            text(Tag(0x0070, 0x0100), VR::CS, "SCALE TO FIT"),
            super::InMemElement::new(
                Tag(0x0070, 0x0102),
                VR::IS,
                PrimitiveValue::Strs([vertical.to_string(), horizontal.to_string()].into()),
            ),
        ])],
    ))
}

fn transform(request: &GspsWriteRequest<'_>) -> Result<[super::InMemElement; 5], Error> {
    let window_ds = |value: f32| -> Result<String, Error> {
        let encoded = format_ds(f64::from(value));
        if !value.is_finite() || encoded.parse::<f32>().ok() != Some(value) {
            return Err(Error::Transform);
        }
        Ok(encoded)
    };
    Ok([
        text(Tag(0x0028, 0x1052), VR::DS, &window_ds(request.rescale[1])?),
        text(Tag(0x0028, 0x1053), VR::DS, &window_ds(request.rescale[0])?),
        text(Tag(0x0028, 0x1054), VR::LO, "US"),
        seq(
            Tag(0x0028, 0x3110),
            vec![Object::from_element_iter([
                text(Tag(0x0028, 0x1050), VR::DS, &window_ds(request.window[0])?),
                text(Tag(0x0028, 0x1051), VR::DS, &window_ds(request.window[1])?),
                text(
                    Tag(0x0028, 0x1056),
                    VR::CS,
                    match request.function {
                        super::VoiFunction::Linear => "LINEAR",
                        super::VoiFunction::LinearExact => "LINEAR_EXACT",
                        super::VoiFunction::Sigmoid => "SIGMOID",
                    },
                ),
            ])],
        ),
        text(
            Tag(0x2050, 0x0020),
            VR::CS,
            match request.polarity {
                PresentationLutShape::Identity => "IDENTITY",
                PresentationLutShape::Inverse => "INVERSE",
            },
        ),
    ])
}

fn write_annotations(graphics: &[PresentationGraphic]) -> Result<[super::InMemElement; 2], Error> {
    if graphics.len() > MAX_GRAPHICS {
        return Err(Error::Annotation);
    }
    let mut remaining_points = 32768_usize;
    let mut output = Vec::with_capacity(graphics.len());
    let layer = || text(Tag(0x0070, 0x0002), VR::CS, "ANNOTATION");
    let float_data = |tag, values: Vec<f32>| {
        super::InMemElement::new(Tag(0x0070, tag), VR::FL, PrimitiveValue::F32(values.into()))
    };
    for graphic in graphics {
        let entry = match graphic {
            PresentationGraphic::Text {
                anchor,
                anchor_visible,
                text: value,
            } => {
                let bare_break = value.split("\r\n").any(|line| line.contains(['\r', '\n']));
                if value.len() > MAX_TEXT_BYTES || bare_break {
                    return Err(Error::Annotation);
                }
                seq(
                    Tag(0x0070, 0x0008),
                    vec![Object::from_element_iter([
                        text(Tag(0x0070, 0x0004), VR::CS, "PIXEL"),
                        text(Tag(0x0070, 0x0006), VR::ST, value),
                        float_data(0x0014, anchor.to_vec()),
                        text(
                            Tag(0x0070, 0x0015),
                            VR::CS,
                            if *anchor_visible { "Y" } else { "N" },
                        ),
                    ])],
                )
            }
            vector => {
                let points = vector.points();
                if points.is_empty() || points.len() > MAX_POINTS {
                    return Err(Error::Annotation);
                }
                remaining_points = remaining_points
                    .checked_sub(points.len())
                    .ok_or(Error::Annotation)?;
                let count = u16::try_from(points.len()).map_err(|_| Error::Annotation)?;
                let mut elements = vec![
                    text(Tag(0x0070, 0x0005), VR::CS, "PIXEL"),
                    super::InMemElement::new(
                        Tag(0x0070, 0x0020),
                        VR::US,
                        PrimitiveValue::from(2_u16),
                    ),
                    super::InMemElement::new(
                        Tag(0x0070, 0x0021),
                        VR::US,
                        PrimitiveValue::from(count),
                    ),
                    float_data(0x0022, points.iter().flatten().copied().collect()),
                    text(
                        Tag(0x0070, 0x0023),
                        VR::CS,
                        if matches!(vector, PresentationGraphic::Point(_)) {
                            "POINT"
                        } else {
                            "POLYLINE"
                        },
                    ),
                ];
                if matches!(vector, PresentationGraphic::Polyline(_))
                    && points.first() == points.last()
                {
                    elements.push(text(Tag(0x0070, 0x0024), VR::CS, "N"));
                }
                seq(
                    Tag(0x0070, 0x0009),
                    vec![Object::from_element_iter(elements)],
                )
            }
        };
        output.push(Object::from_element_iter([layer(), entry]));
    }
    Ok([
        seq(
            Tag(0x0070, 0x0060),
            vec![Object::from_element_iter([
                layer(),
                text(Tag(0x0070, 0x0062), VR::IS, "1"),
            ])],
        ),
        seq(Tag(0x0070, 0x0001), output),
    ])
}
