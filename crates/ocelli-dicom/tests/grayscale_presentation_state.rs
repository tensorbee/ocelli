//! Hand-computed PS3.3 C.10.4, C.10.5, C.11.1, C.11.2.1.3.2 and C.11.6 fixtures.

use dicom_core::header::DataElement;
use dicom_core::{DicomValue, Length, PrimitiveValue, Tag, VR};
use dicom_object::mem::InMemElement;
use dicom_object::{FileMetaTableBuilder, InMemDicomObject};
use ocelli_core::Stored;
use ocelli_dicom::{
    GrayscalePresentationState, PresentationArea, PresentationGraphic, PresentationStateError,
    PresentationTarget, parse_part10, read_grayscale_presentation_state,
};
use ocelli_pixel::PhotometricInterpretation;

const GSPS: &str = "1.2.840.10008.5.1.4.1.1.11.1";
const CT: &str = "1.2.840.10008.5.1.4.1.1.2";
const STUDY: &str = "2.25.2581";
const SERIES: &str = "2.25.2582";
const SOURCE: &str = "2.25.2583";
const STATE: &str = "2.25.2584";
const EXPLICIT_LE: &str = "1.2.840.10008.1.2.1";
const IMPLICIT_LE: &str = "1.2.840.10008.1.2";
const EXPLICIT_BE: &str = "1.2.840.10008.1.2.2";

fn scalar(group: u16, tag: u16, vr: VR, value: impl Into<PrimitiveValue>) -> InMemElement {
    DataElement::new(Tag(group, tag), vr, value.into())
}

fn sequence(group: u16, tag: u16, item: InMemDicomObject) -> InMemElement {
    DataElement::new(
        Tag(group, tag),
        VR::SQ,
        DicomValue::new_sequence(vec![item], Length::UNDEFINED),
    )
}

fn image_reference(frame: Option<&str>) -> InMemElement {
    let mut entries = vec![
        scalar(0x0008, 0x1150, VR::UI, CT),
        scalar(0x0008, 0x1155, VR::UI, SOURCE),
    ];
    if let Some(frame) = frame {
        entries.push(scalar(0x0008, 0x1160, VR::IS, frame));
    }
    sequence(0x0008, 0x1140, InMemDicomObject::from_element_iter(entries))
}

fn displayed_area(aspect: InMemElement) -> InMemElement {
    sequence(
        0x0070,
        0x005a,
        InMemDicomObject::from_element_iter([
            scalar(0x0070, 0x0052, VR::SL, PrimitiveValue::I32([2, 1].into())),
            scalar(0x0070, 0x0053, VR::SL, PrimitiveValue::I32([3, 2].into())),
            scalar(0x0070, 0x0100, VR::CS, "SCALE TO FIT"),
            aspect,
        ]),
    )
}

fn fixture(
    frame: Option<&str>,
    graphics_unit: &str,
    spatial: Option<InMemElement>,
) -> InMemDicomObject {
    let mut entries = vec![
        scalar(0x0008, 0x0016, VR::UI, GSPS),
        scalar(0x0008, 0x0018, VR::UI, STATE),
        scalar(0x0008, 0x0060, VR::CS, "PR"),
        sequence(
            0x0008,
            0x1115,
            InMemDicomObject::from_element_iter([
                image_reference(frame),
                scalar(0x0020, 0x000e, VR::UI, SERIES),
            ]),
        ),
        scalar(0x0020, 0x000d, VR::UI, STUDY),
        scalar(0x0028, 0x1052, VR::DS, "0"),
        scalar(0x0028, 0x1053, VR::DS, "2"),
        scalar(0x0028, 0x1054, VR::LO, "US"),
        sequence(
            0x0028,
            0x3110,
            InMemDicomObject::from_element_iter([
                scalar(0x0028, 0x1050, VR::DS, "3"),
                scalar(0x0028, 0x1051, VR::DS, "6"),
                scalar(0x0028, 0x1056, VR::CS, "LINEAR_EXACT"),
            ]),
        ),
        sequence(
            0x0070,
            0x0001,
            InMemDicomObject::from_element_iter([
                scalar(0x0070, 0x0002, VR::CS, "ANNOTATION"),
                sequence(
                    0x0070,
                    0x0009,
                    InMemDicomObject::from_element_iter([
                        scalar(0x0070, 0x0005, VR::CS, graphics_unit),
                        scalar(0x0070, 0x0020, VR::US, 2_u16),
                        scalar(0x0070, 0x0021, VR::US, 1_u16),
                        scalar(
                            0x0070,
                            0x0022,
                            VR::FL,
                            PrimitiveValue::F32([1.5, 0.5].into()),
                        ),
                        scalar(0x0070, 0x0023, VR::CS, "POINT"),
                    ]),
                ),
            ]),
        ),
        displayed_area(scalar(
            0x0070,
            0x0102,
            VR::IS,
            PrimitiveValue::Strs(["2".to_owned(), "1".to_owned()].into()),
        )),
        sequence(
            0x0070,
            0x0060,
            InMemDicomObject::from_element_iter([
                scalar(0x0070, 0x0002, VR::CS, "ANNOTATION"),
                scalar(0x0070, 0x0062, VR::IS, "10"),
            ]),
        ),
        scalar(0x2050, 0x0020, VR::CS, "INVERSE"),
    ];
    entries.extend(spatial);
    InMemDicomObject::from_element_iter(entries)
}

fn read(
    fixture: InMemDicomObject,
    syntax: &str,
) -> Result<GrayscalePresentationState, Box<dyn std::error::Error>> {
    let object = fixture.with_meta(FileMetaTableBuilder::new().transfer_syntax(syntax))?;
    let mut bytes = Vec::new();
    object.write_all(&mut bytes)?;
    let document = parse_part10(&bytes)?;
    Ok(read_grayscale_presentation_state(&document)?)
}

fn target() -> PresentationTarget<'static> {
    PresentationTarget {
        study: STUDY,
        series: SERIES,
        class: CT,
        instance: SOURCE,
        frame: 0,
        frames: 1,
        columns: 4,
        rows: 3,
        photometric: PhotometricInterpretation::Monochrome1,
    }
}

#[test]
fn exact_crop_aspect_and_shape_in_both_little_endian_syntaxes()
-> Result<(), Box<dyn std::error::Error>> {
    for syntax in [EXPLICIT_LE, IMPLICIT_LE] {
        let state = read(fixture(None, "PIXEL", None), syntax)?;
        // The first pixel center in the declared crop is at source edge (1.5, 0.5).
        assert_eq!(state.graphics(), &[PresentationGraphic::Point([1.5, 0.5])]);
        assert_eq!(
            state.select(target())?,
            PresentationArea {
                column: 1,
                row: 0,
                columns: 2,
                rows: 2,
                spacing: [2.0, 1.0],
            }
        );
        for (input, output) in [(0., 255.0_f32), (1., 170.), (2., 85.), (3., 0.)] {
            assert_eq!(
                state.chain().apply(Stored(input)).0.round().to_bits(),
                output.to_bits()
            );
        }
    }
    Ok(())
}

#[test]
fn scale_to_fit_requires_finite_axes_and_crop_extents() -> Result<(), Box<dyn std::error::Error>> {
    let with_spacing = |row: &str, column: &str| {
        let mut state = fixture(None, "PIXEL", None);
        state.put(displayed_area(scalar(
            0x0070,
            0x0101,
            VR::DS,
            PrimitiveValue::Strs([row.to_owned(), column.to_owned()].into()),
        )));
        state
    };
    let valid = read(with_spacing("2", "1"), EXPLICIT_LE)?;
    assert_eq!(
        valid.select(target())?.spacing.map(f64::to_bits),
        [2.0_f64.to_bits(), 1.0_f64.to_bits()]
    );
    assert_eq!(valid.pixel_aspect_ratio(), Some([2, 1]));
    assert_eq!(
        read(with_spacing("+.375E-2", "2.5E-3"), EXPLICIT_LE)?.pixel_aspect_ratio(),
        Some([3, 2])
    );
    assert_eq!(
        read(with_spacing("2.5E-3", "+.375E-2"), EXPLICIT_LE)?.pixel_aspect_ratio(),
        Some([2, 3])
    );
    let outside_is = read(with_spacing("1.00000000000001", "1"), EXPLICIT_LE)?;
    assert!(outside_is.select(target()).is_ok());
    assert_eq!(outside_is.pixel_aspect_ratio(), None);
    for (row, column) in [("1E-309", "1"), ("1", "1E-309"), ("1", "6E-309")] {
        let error = read(with_spacing(row, column), EXPLICIT_LE)
            .err()
            .ok_or("accepted unrepresentable presentation geometry")?;
        assert!(matches!(
            error.downcast_ref::<PresentationStateError>(),
            Some(PresentationStateError::DisplayArea)
        ));
    }
    Ok(())
}

#[test]
fn explicit_frame_matches_exact_source_and_implicit_requires_single_frame()
-> Result<(), Box<dyn std::error::Error>> {
    let selected = read(fixture(Some("2"), "PIXEL", None), EXPLICIT_LE)?;
    let exact = PresentationTarget {
        frame: 1,
        frames: 2,
        ..target()
    };
    assert!(selected.select(exact).is_ok());
    let wrong = PresentationTarget {
        frame: 0,
        frames: 2,
        ..target()
    };
    assert_eq!(
        selected.select(wrong),
        Err(PresentationStateError::Reference)
    );
    let wrong_series = PresentationTarget {
        frame: 1,
        frames: 2,
        series: "2.25.1",
        ..target()
    };
    assert_eq!(
        selected.select(wrong_series),
        Err(PresentationStateError::Reference)
    );
    let no_frame = read(fixture(None, "PIXEL", None), EXPLICIT_LE)?;
    assert_eq!(
        no_frame.select(PresentationTarget {
            frame: 0,
            frames: 2,
            ..target()
        }),
        Err(PresentationStateError::Reference)
    );
    assert_eq!(
        no_frame.select(PresentationTarget {
            columns: 2,
            ..target()
        }),
        Err(PresentationStateError::DisplayArea)
    );
    Ok(())
}

#[test]
fn active_unsupported_modules_refuse_the_complete_state() {
    for (document, syntax, expected) in [
        (
            fixture(None, "PIXEL", Some(scalar(0x0070, 0x0042, VR::US, 90_u16))),
            EXPLICIT_LE,
            PresentationStateError::Unsupported,
        ),
        (
            fixture(
                None,
                "PIXEL",
                Some(scalar(0x0018, 0x1600, VR::CS, "RECTANGULAR")),
            ),
            EXPLICIT_LE,
            PresentationStateError::Unsupported,
        ),
        (
            fixture(None, "DISPLAY", None),
            EXPLICIT_LE,
            PresentationStateError::Annotation,
        ),
        (
            fixture(Some("0"), "PIXEL", None),
            EXPLICIT_LE,
            PresentationStateError::Reference,
        ),
        (
            fixture(None, "PIXEL", None),
            EXPLICIT_BE,
            PresentationStateError::Syntax,
        ),
    ] {
        let error = read(document, syntax).err();
        assert_eq!(
            error.as_deref().and_then(|error| error.downcast_ref()),
            Some(&expected)
        );
    }
}

#[test]
fn accepts_plain_pixel_polyline_and_text_in_declared_layer_order()
-> Result<(), Box<dyn std::error::Error>> {
    let line = sequence(
        0x0070,
        0x0009,
        InMemDicomObject::from_element_iter([
            scalar(0x0070, 0x0005, VR::CS, "PIXEL"),
            scalar(0x0070, 0x0020, VR::US, 2_u16),
            scalar(0x0070, 0x0021, VR::US, 2_u16),
            scalar(
                0x0070,
                0x0022,
                VR::FL,
                PrimitiveValue::F32(vec![0.5, 0.5, 2.5, 1.5].into()),
            ),
            scalar(0x0070, 0x0023, VR::CS, "POLYLINE"),
            scalar(0x0070, 0x0024, VR::CS, "N"),
        ]),
    );
    let label = sequence(
        0x0070,
        0x0008,
        InMemDicomObject::from_element_iter([
            scalar(0x0070, 0x0004, VR::CS, "PIXEL"),
            scalar(0x0070, 0x0006, VR::ST, "Synthetic annotation"),
            scalar(
                0x0070,
                0x0014,
                VR::FL,
                PrimitiveValue::F32([1.5, 0.5].into()),
            ),
            scalar(0x0070, 0x0015, VR::CS, "Y"),
        ]),
    );
    let group = |name, contents| {
        InMemDicomObject::from_element_iter([scalar(0x0070, 0x0002, VR::CS, name), contents])
    };
    let layer = |name, order| {
        InMemDicomObject::from_element_iter([
            scalar(0x0070, 0x0002, VR::CS, name),
            scalar(0x0070, 0x0062, VR::IS, order),
        ])
    };
    let mut doc = fixture(None, "PIXEL", None);
    doc.put(DataElement::new(
        Tag(0x0070, 0x0001),
        VR::SQ,
        DicomValue::new_sequence(
            [group("LINE", line), group("LABEL", label)],
            Length::UNDEFINED,
        ),
    ));
    doc.put(DataElement::new(
        Tag(0x0070, 0x0060),
        VR::SQ,
        DicomValue::new_sequence([layer("LINE", "3"), layer("LABEL", "1")], Length::UNDEFINED),
    ));
    let state = read(doc, EXPLICIT_LE)?;
    assert!(state.select(target()).is_ok());
    assert_eq!(
        state.graphics(),
        &[
            PresentationGraphic::Text {
                anchor: [1.5, 0.5],
                anchor_visible: true,
                text: "Synthetic annotation".to_owned(),
            },
            PresentationGraphic::Polyline(vec![[0.5, 0.5], [2.5, 1.5]]),
        ]
    );
    Ok(())
}
