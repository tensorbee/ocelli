#![allow(clippy::expect_used, clippy::panic)]

use super::*;
use crate::frame_geometry::GeometryValue;
use crate::{DuplicateSources, FunctionalGroupSource, NormalizedOverlay, OverlayPart10};
use std::time::Duration;

const BUDGET: usize = 256 * 1024;
const CLASS: &str = "1.2.840.10008.5.1.4.1.1.7.2";
const SOURCE: &str = "2.25.264004";
const FOR: &str = "2.25.264002";
const POSITIONS: [[f64; 3]; 3] = [[10., 20., 30.], [10.8, 19.4, 30.], [12.8, 17.9, 30.]];
const COLOURS: [[u16; 3]; 2] = [[65535, 32896, 32896], [32768, 32896, 32896]];

fn geometry_values<const N: usize>(values: [f64; N]) -> GeometryValue<N> {
    GeometryValue {
        values,
        source: FunctionalGroupSource::TopLevel,
        duplicates: DuplicateSources::default(),
    }
}

fn geometry(position: [f64; 3]) -> FrameGeometry {
    FrameGeometry::from_native_geometry(
        1,
        3,
        geometry_values(position),
        geometry_values([0.6, 0.8, 0., 0., 0., 1.]),
        geometry_values([0.7, 0.5]),
        None,
    )
    .expect("independently defined oblique synthetic geometry")
    .with_native_slice_spacing(Some(2.0), None)
}

fn frame<'a>(
    geometry: &'a FrameGeometry,
    frame_number: u32,
    labels: &'a [u16],
) -> BinarySegExportFrame<'a> {
    BinarySegExportFrame {
        geometry,
        frame_of_reference_uid: FOR,
        sop_class_uid: CLASS,
        sop_instance_uid: SOURCE,
        frame_number: NonZeroU32::new(frame_number),
        labels,
    }
}

fn snapshot<'a>(
    segments: &'a [BinarySegExportSegment<'a>],
    frames: &'a [BinarySegExportFrame<'a>],
) -> BinarySegExport<'a> {
    BinarySegExport {
        study_instance_uid: "2.25.264001",
        source_series_instance_uid: "2.25.264003",
        sop_instance_uid: "2.25.264005",
        series_instance_uid: "2.25.264015",
        dimension_organization_uid: "2.25.264025",
        content_created_at: UNIX_EPOCH + Duration::from_secs(1_767_268_800),
        source_lossy: false,
        source_lossy_ratio: None,
        source_lossy_method: None,
        segments,
        frames,
    }
}

fn palette() -> [BinarySegExportSegment<'static>; 2] {
    let [white, grey] = COLOURS;
    [
        BinarySegExportSegment {
            number: 1,
            label: "White phantom marker",
            cielab: Some(white),
        },
        BinarySegExportSegment {
            number: 2,
            label: "Grey phantom marker",
            cielab: Some(grey),
        },
    ]
}

fn pixel_value(part10: &[u8]) -> &[u8] {
    let marker = [0xe0, 0x7f, 0x10, 0, b'O', b'B', 0, 0];
    let offset = part10
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("explicit OB pixel data");
    let rest = part10
        .get(offset + marker.len()..)
        .expect("pixel data value");
    let (length, value) = rest
        .split_first_chunk::<4>()
        .expect("32-bit OB value length");
    assert_eq!(
        u32::try_from(value.len()).expect("small fixture"),
        u32::from_le_bytes(*length)
    );
    value
}

fn read(part10: &[u8]) -> crate::BinarySeg {
    let NormalizedOverlay::Binary(value) = OverlayPart10::new(part10)
        .expect("emitted Part 10 envelope")
        .read_overlay(BUDGET)
        .expect("F-251 shared Part 10 ingest")
    else {
        panic!("expected BINARY SEG")
    };
    value
}

fn write_fixture(name: &str, bytes: &[u8]) -> Result<()> {
    if let Some(directory) = std::env::var_os("OCELLI_F264_SYNTHETIC_OUTPUT") {
        let path = std::path::Path::new(&directory).join(name);
        std::fs::write(path, bytes).expect("write requested synthetic witness outside source");
    }
    Ok(())
}

#[test]
fn binary_seg_writer_w6_crosses_a_byte_and_preserves_colours() -> Result<()> {
    let [_, position, _] = POSITIONS;
    let geometry = geometry(position);
    let frames = [frame(&geometry, 2, &[1, 2, 1])];
    let segments = palette();
    let input = snapshot(&segments, &frames);
    let written = write_binary_seg(&input, BUDGET)?;
    assert_eq!(pixel_value(&written.bytes), [0x15, 0x00]);
    assert_eq!(written.segment_numbers, [(1, 1), (2, 2)]);
    assert!(written.skipped_segments.is_empty());
    let round_trip = read(&written.bytes);
    assert_eq!(round_trip.frame_of_reference_uid, FOR);
    assert_eq!(
        round_trip
            .segments
            .iter()
            .map(|s| s.recommended_cielab.expect("colour"))
            .collect::<Vec<_>>(),
        COLOURS
    );
    let [a, b] = round_trip.frames.as_slice() else {
        panic!("expected two masks")
    };
    assert_eq!(a.labels, [1, 0, 1]);
    assert_eq!(b.labels, [0, 2, 0]);
    for item in [a, b] {
        assert_eq!(
            item.geometry
                .plane()
                .position_vector()
                .to_array()
                .map(f64::to_bits),
            position.map(f64::to_bits)
        );
        let [reference] = item
            .derivation
            .as_ref()
            .expect("source derivation")
            .references
            .as_slice()
        else {
            panic!("expected one reference")
        };
        assert_eq!(reference.sop_instance_uid, SOURCE);
        assert_eq!(reference.sop_class_uid, CLASS);
        assert_eq!(
            reference.frame_numbers.as_deref(),
            Some(NonZeroU32::new(2).as_slice())
        );
    }
    write_fixture("w6-binary-seg.dcm", &written.bytes)
}

#[test]
fn binary_seg_writer_r1_keeps_nonuniform_source_positions_and_frame_references() -> Result<()> {
    let [a, b, c] = POSITIONS.map(geometry);
    let frames = [
        frame(&a, 1, &[1, 0, 1]),
        frame(&b, 2, &[2, 1, 0]),
        frame(&c, 3, &[1, 1, 0]),
    ];
    let segments = palette();
    let mut input = snapshot(&segments, &frames);
    input.sop_instance_uid = "2.25.264006";
    input.series_instance_uid = "2.25.264016";
    input.dimension_organization_uid = "2.25.264026";
    let written = write_binary_seg(&input, BUDGET)?;
    assert_eq!(pixel_value(&written.bytes), [0xd5, 0x02]);
    let round_trip = read(&written.bytes);
    let [a, b, c, d] = round_trip.frames.as_slice() else {
        panic!("expected four masks")
    };
    let [p0, p1, p2] = POSITIONS;
    for (item, position, number, labels, frame_number) in [
        (a, p0, 1, [1, 0, 1], 1),
        (b, p1, 1, [0, 1, 0], 2),
        (c, p2, 1, [1, 1, 0], 3),
        (d, p1, 2, [2, 0, 0], 2),
    ] {
        assert_eq!(
            item.geometry
                .plane()
                .position_vector()
                .to_array()
                .map(f64::to_bits),
            position.map(f64::to_bits)
        );
        assert_eq!(
            item.geometry.slice_thickness_mm().map(f64::to_bits),
            Some(2.0_f64.to_bits())
        );
        assert_eq!(item.geometry.spacing_between_slices_mm(), None);
        assert_eq!(item.labels, labels);
        assert_eq!(item.segment_number, number);
        let [reference] = item
            .derivation
            .as_ref()
            .expect("source derivation")
            .references
            .as_slice()
        else {
            panic!("one reference")
        };
        assert_eq!(
            reference.frame_numbers.as_deref(),
            Some(NonZeroU32::new(frame_number).as_slice())
        );
    }
    write_fixture("r1-nonuniform-ipp-seg.dcm", &written.bytes)
}

#[test]
fn binary_seg_writer_reports_missing_colour_and_remaps_surviving_sparse_numbers() -> Result<()> {
    let [_, position, _] = POSITIONS;
    let geometry = geometry(position);
    let segments = [
        BinarySegExportSegment {
            number: 1,
            label: "No PCS",
            cielab: None,
        },
        BinarySegExportSegment {
            number: 7,
            label: "Pâle",
            cielab: Some([65535, 32896, 32896]),
        },
    ];
    let frames = [frame(&geometry, 2, &[1, 7, 7])];
    let written = write_binary_seg(&snapshot(&segments, &frames), BUDGET)?;
    assert_eq!(written.skipped_segments, [1]);
    assert_eq!(written.segment_numbers, [(7, 1)]);
    assert_eq!(pixel_value(&written.bytes), [0x06, 0]);
    let round_trip = read(&written.bytes);
    let [segment] = round_trip.segments.as_slice() else {
        panic!("only one colour is declared")
    };
    assert_eq!(segment.label, "Pâle");
    assert_eq!(segment.number, 1);
    let frames = [frame(&geometry, 2, &[1, 1, 1])];
    assert_eq!(
        write_binary_seg(&snapshot(&segments, &frames), BUDGET).expect_err("none can be emitted"),
        WriteError::MissingColour {
            skipped_segments: vec![1]
        }
    );
    Ok(())
}

#[test]
fn binary_seg_writer_checks_exact_workspace_and_preserves_source_history() -> Result<()> {
    let [_, position, _] = POSITIONS;
    let geometry = geometry(position);
    let frames = [frame(&geometry, 2, &[1, 2, 1])];
    let segments = palette();
    let mut input = snapshot(&segments, &frames);
    input.source_lossy = true;
    input.source_lossy_ratio = Some("12.5");
    input.source_lossy_method = Some("ISO_10918_1");
    let (mut short, mut exact) = (0, BUDGET);
    while exact - short > 1 {
        let limit = short + (exact - short) / 2;
        match write_binary_seg(&input, limit) {
            Ok(_) => exact = limit,
            Err(WriteError::Budget) => short = limit,
            Err(e) => return Err(e),
        }
    }
    assert_eq!(
        write_binary_seg(&input, exact - 1).expect_err("one byte short"),
        WriteError::Budget
    );
    let written = write_binary_seg(&input, exact)?;
    eprintln!(
        "F264 writer exact workspace {exact} B including {} B Part 10 output",
        written.bytes.len()
    );
    assert_eq!(pixel_value(&written.bytes), [0x15, 0]);
    let parsed = crate::parse_part10(&written.bytes).expect("generated Part 10");
    let object = parsed.object();
    for (tag, expected) in [
        (Tag(0x0028, 0x2110), "01"),
        (Tag(0x0028, 0x2112), "12.5"),
        (Tag(0x0028, 0x2114), "ISO_10918_1"),
    ] {
        let value = object
            .element(tag)
            .expect("required lossy evidence")
            .to_str()
            .expect("text value");
        assert_eq!(value.trim(), expected);
    }
    let other = BinarySegExportFrame {
        frame_of_reference_uid: "2.25.23",
        ..frame(&geometry, 3, &[1, 0, 0])
    };
    let frames = [frame(&geometry, 2, &[1, 2, 1]), other];
    assert_eq!(
        write_binary_seg(&snapshot(&segments, &frames), BUDGET).expect_err("source FoRs disagree"),
        WriteError::FrameOfReference
    );
    Ok(())
}

#[test]
fn binary_seg_writer_ac10_keeps_only_coloured_constituents() -> Result<()> {
    let [_, b, c] = POSITIONS.map(geometry);
    let [white, grey] = palette();
    let segments = [
        white,
        grey,
        BinarySegExportSegment {
            number: 3,
            label: "Uncoloured phantom marker",
            cielab: None,
        },
    ];
    let frames = [frame(&b, 2, &[1, 2, 1]), frame(&c, 3, &[3, 3, 0])];
    let mut input = snapshot(&segments, &frames);
    input.sop_instance_uid = "2.25.264007";
    input.series_instance_uid = "2.25.264017";
    input.dimension_organization_uid = "2.25.264027";
    let written = write_binary_seg(&input, BUDGET)?;
    assert_eq!(written.skipped_segments, [3]);
    assert_eq!(written.segment_numbers, [(1, 1), (2, 2)]);
    assert_eq!(pixel_value(&written.bytes), [0x15, 0]);
    assert_eq!(read(&written.bytes).frames.len(), 2);
    write_fixture("ac10-colour-omission.dcm", &written.bytes)
}

#[test]
fn binary_seg_writer_avoids_asserting_no_overlap_on_coincident_source_planes() -> Result<()> {
    let [_, position, _] = POSITIONS;
    let first = geometry(position);
    let [x, y, z] = position;
    let second = geometry([x, y, z + 1.0]);
    // The two images' IPPs differ along the column direction, so the
    // physical planes can overlap and user labels may belong to either.
    let frames = [frame(&first, 2, &[1, 0, 0]), frame(&second, 3, &[0, 2, 0])];
    let segments = palette();
    let written = write_binary_seg(&snapshot(&segments, &frames), BUDGET)?;
    let parsed = crate::parse_part10(&written.bytes).expect("generated Part 10");
    let overlap = parsed
        .object()
        .element(Tag(0x0062, 0x0013))
        .expect("overlap evidence")
        .to_str()
        .expect("CS");
    assert_eq!(overlap.trim(), "UNDEFINED");
    Ok(())
}

/// PS3.3 C.8.20.2 and 10.16, with a literal synthetic provenance tuple.
#[test]
fn prompted_export_binds_model_prompt_operator_and_pixels()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let geometry = geometry(POSITIONS[0]);
    let segments = palette();
    let frames = [frame(&geometry, 1, &[0, 1, 0])];
    let input = snapshot(&segments[..1], &frames);
    let provenance = PromptedSegProvenance {
        annotation: crate::AnnotationProvenance {
            tool: "Point",
            engine_version: "0.9",
            operator: "Reader A",
            algorithm: Some(crate::AnnotationAlgorithm {
                name: "Model A",
                version: Some("1.4"),
            }),
        },
        model_sha256: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        seed: [1, 0, 0],
        end: [1, 0],
        seed_source_uid: SOURCE,
        propagate: false,
    };
    let output = write_prompted_binary_seg(&input, &provenance, BUDGET)?;
    assert_eq!(pixel_value(&output.bytes), &[2, 0]);
    let reader = dicom_object::from_reader(output.bytes.as_slice())?;
    let segment = reader
        .element_by_name("SegmentSequence")?
        .items()
        .and_then(|items| items.first())
        .ok_or("segment")?;
    let algorithm = segment
        .element(Tag(0x0062, 0x0007))?
        .items()
        .and_then(|items| items.first())
        .ok_or("algorithm")?;
    assert_eq!(algorithm.element(Tag(0x0066, 0x0036))?.to_str()?, "Model A");
    assert_eq!(algorithm.element(Tag(0x0066, 0x0031))?.to_str()?, "1.4");
    let text = algorithm.element(Tag(0x0066, 0x0032))?.to_str()?;
    let parameters: serde_json::Value = serde_json::from_str(&text)?;
    assert_eq!(
        parameters
            .get("modelSha256")
            .and_then(serde_json::Value::as_str),
        Some(provenance.model_sha256)
    );
    assert_eq!(parameters.get("seed"), Some(&serde_json::json!([1, 0, 0])));
    assert_eq!(
        parameters
            .get("seedSource")
            .and_then(serde_json::Value::as_str),
        Some(SOURCE)
    );
    assert_eq!(
        parameters.get("kind").and_then(serde_json::Value::as_str),
        Some("Point")
    );
    assert_eq!(reader.element(Tag(0x0070, 0x0084))?.to_str()?, "Reader A");

    let bad = PromptedSegProvenance {
        model_sha256: "invalid",
        ..provenance
    };
    assert_eq!(
        write_prompted_binary_seg(&input, &bad, BUDGET).expect_err("invalid provenance"),
        BinarySegWriteError::Provenance
    );
    let legacy = write_binary_seg(&input, BUDGET)?;
    assert_eq!(pixel_value(&legacy.bytes), &[2, 0]);
    let legacy = dicom_object::from_reader(legacy.bytes.as_slice())?;
    let segment = legacy
        .element_by_name("SegmentSequence")?
        .items()
        .and_then(|items| items.first())
        .ok_or("legacy segment")?;
    assert!(segment.element(Tag(0x0062, 0x0007)).is_err());
    Ok(())
}

/// PS3.3 C.8.20.2.2 and C.12.2. A non-emitted slice was still a model input.
#[test]
fn prompted_seg_references_the_whole_tensor_with_one_emitted_frame()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let seed_geometry = geometry(POSITIONS[0]);
    let other_geometry = geometry(POSITIONS[1]);
    let segments = palette();
    let other_uid = "2.25.264099";
    let frames = [
        frame(&seed_geometry, 0, &[0, 1, 0]),
        BinarySegExportFrame {
            sop_instance_uid: other_uid,
            ..frame(&other_geometry, 0, &[])
        },
    ];
    let mut input = snapshot(segments.get(..1).ok_or("one segment")?, &frames);
    // The other slice was lossy even though there is no output mask on it.
    input.source_lossy = true;
    input.source_lossy_ratio = Some("5");
    input.source_lossy_method = Some("ISO_10918_1");
    let provenance = PromptedSegProvenance {
        annotation: crate::AnnotationProvenance {
            tool: "Point",
            engine_version: "0.9",
            operator: "Reader A",
            algorithm: Some(crate::AnnotationAlgorithm {
                name: "Model A",
                version: Some("1.4"),
            }),
        },
        model_sha256: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        seed: [1, 0, 0],
        end: [1, 0],
        seed_source_uid: SOURCE,
        propagate: false,
    };
    let output = write_prompted_binary_seg(&input, &provenance, BUDGET)?;
    assert_eq!(pixel_value(&output.bytes), &[2, 0]);
    let reader = dicom_object::from_reader(output.bytes.as_slice())?;
    assert_eq!(reader.element(Tag(0x0028, 0x0008))?.to_str()?, "1");
    assert_eq!(reader.element(Tag(0x0028, 0x2110))?.to_str()?, "01");
    assert_eq!(reader.element(Tag(0x0028, 0x2112))?.to_str()?, "5");
    let series = reader
        .element(Tag(0x0008, 0x1115))?
        .items()
        .and_then(|items| items.first())
        .ok_or("one common referenced series")?;
    let instances = series
        .element(Tag(0x0008, 0x114a))?
        .items()
        .ok_or("common references")?;
    let references: Vec<_> = instances
        .iter()
        .map(|item| Ok(item.element(Tag(0x0008, 0x1155))?.to_str()?.into_owned()))
        .collect::<std::result::Result<_, Box<dyn std::error::Error>>>()?;
    assert_eq!(references, [SOURCE, other_uid]);
    assert_eq!(read(&output.bytes).frames.len(), 1);
    Ok(())
}
