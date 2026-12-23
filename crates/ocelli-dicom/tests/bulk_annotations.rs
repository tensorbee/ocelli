//! Synthetic content trees use PS3.3 section 8.8 code tuples and PS3.16 CIDs
//! 7460 and 7470 for the UCUM millimeter and SNOMED CT length. The binary
//! bytes below are hand-assembled from the F-141 v1 wire layout.

use ocelli_dicom::{
    BulkAnnotationError, Concept, ContentItem, MeasurementConcept, MeasurementUnit, TidSource,
    measurement_item, read_bulk_annotations, write_bulk_annotations, write_tid1500,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const BULK_START: usize = 4_000;
const HEADER: &[u8] = b"OCABULK\0\x01\x00\x00\x00\xa0\x0f\x00\x00\xa0\x0f\x00\x00";
const LENGTH_RECORD: &[u8] = b"\x3f\x00\x00\x00\x00\x00\x00\x00\x1c\x00\
    \x03\x00\x00\x00NUM\x03\x00\x00\x00SCT\x09\x00\x00\x00410668003\
    \x06\x00\x00\x00Length\x00\x00\x00\x00\x00\x00\x25\x40\
    \x02\x00\x00\x00mm\x02\x00\x00\x00mm";

fn length() -> Result<ContentItem, &'static str> {
    measurement_item(
        MeasurementConcept::Length,
        MeasurementUnit::Millimeter,
        10.5,
    )
    .ok_or("length fixture")
}

fn literal_collection() -> Vec<u8> {
    let mut output = HEADER.to_vec();
    for _ in 0..BULK_START {
        output.extend_from_slice(LENGTH_RECORD);
    }
    output
}

fn node(value_type: &str, value: &str, meaning: &str) -> ContentItem {
    ContentItem {
        relationship: Some("CONTAINS".to_owned()),
        value_type: value_type.to_owned(),
        concept: Concept {
            scheme: "DCM".to_owned(),
            value: value.to_owned(),
            meaning: meaning.to_owned(),
        },
        children: Vec::new(),
        text: None,
        number: None,
        unit: None,
        unit_meaning: None,
        unit_version: None,
        code: None,
        uid: None,
        sop_class: None,
        sop_instance: None,
        frame: None,
        graphic: None,
        points: None,
        frame_of_reference: None,
    }
}

#[test]
fn literal_v1_documents_agree_in_both_directions() -> TestResult {
    let items = vec![length()?; BULK_START];
    let literal = literal_collection();
    assert_eq!(literal.len(), 268_020);
    assert_eq!(write_bulk_annotations(&items)?, literal);
    assert_eq!(read_bulk_annotations(&literal)?, items);
    Ok(())
}

#[test]
fn threshold_counts_nested_content_and_preserves_mixed_fields() -> TestResult {
    let mut root = node("CONTAINER", "125007", "Measurement Group");
    root.relationship = None;
    let mut tracking = node("UIDREF", "112040", "Tracking Unique Identifier");
    tracking.uid = Some("2.25.9181".to_owned());
    let mut length = length()?;
    length.relationship = Some("CONTAINS".to_owned());
    length.number = Some(f64::from_bits(0x3ff0_0000_0000_0001));
    length.unit_version = Some("1.4".to_owned());

    let mut space = node("SCOORD3D", "111030", "Image Region");
    space.relationship = Some("INFERRED_FROM".to_owned());
    space.graphic = Some("POINT".to_owned());
    space.frame_of_reference = Some("2.25.9182".to_owned());
    space.points = Some(vec![vec![-0.0, 1.125, -9.25]]);
    let mut image = node("IMAGE", "121112", "Source of Measurement");
    image.relationship = Some("SELECTED_FROM".to_owned());
    image.sop_class = Some("1.2.840.10008.5.1.4.1.1.2".to_owned());
    image.sop_instance = Some("2.25.9183".to_owned());
    image.frame = Some(7);
    space.children.push(image);

    let mut provenance = node("TEXT", "121106", "Comment");
    provenance.text = Some("synthetic review Ω".to_owned());
    let mut category = node("CODE", "121071", "Finding");
    category.code = Some(Concept {
        scheme: "99OCELLI".to_owned(),
        value: "TEST".to_owned(),
        meaning: "Synthetic finding".to_owned(),
    });
    root.children.extend([
        tracking.clone(),
        length,
        space,
        tracking,
        provenance,
        category,
    ]);

    // One root, six immediate children and one grandchild.
    let mut items = vec![root];
    items.extend(std::iter::repeat_n(self::length()?, 3991));
    assert_eq!(
        write_bulk_annotations(&items),
        Err(BulkAnnotationError::Limit)
    );
    items.push(self::length()?);

    let decoded = read_bulk_annotations(&write_bulk_annotations(&items)?)?;
    assert_eq!(decoded, items);
    let children = &decoded.first().ok_or("measurement group")?.children;
    let value = children
        .get(1)
        .and_then(|child| child.number)
        .ok_or("number")?;
    assert_eq!(value.to_bits(), 0x3ff0_0000_0000_0001);
    let coordinate = children
        .get(2)
        .and_then(|child| child.points.as_ref())
        .and_then(|points| points.first())
        .and_then(|point| point.first())
        .ok_or("coordinate")?;
    assert_eq!(coordinate.to_bits(), (-0.0_f64).to_bits());
    Ok(())
}

fn overwrite(bytes: &mut [u8], at: usize, replacement: &[u8]) -> Result<(), &'static str> {
    let target = bytes
        .get_mut(at..at + replacement.len())
        .ok_or("mutation location")?;
    target.copy_from_slice(replacement);
    Ok(())
}

#[test]
fn malformed_lengths_counts_versions_and_numeric_fields_refuse() -> TestResult {
    let literal = literal_collection();
    let cases: &[(usize, &[u8])] = &[
        (0, b"X"),                             // magic
        (8, &[2, 0]),                          // version
        (10, &[1, 0]),                         // reserved
        (12, &[0xff; 4]),                      // claimed roots
        (16, &[0xff; 4]),                      // claimed nodes
        (20, &[0xff; 4]),                      // first record length
        (24, &[0xff; 4]),                      // first child count
        (28, &[0x1c, 0x80]),                   // unknown optional bit
        (30, &[0xff; 4]),                      // value-type length
        (34, &[0xff]),                         // value-type UTF-8
        (67, &[0, 0, 0, 0, 0, 0, 0xf0, 0x7f]), // nonfinite f64
    ];
    for &(offset, replacement) in cases {
        let mut changed = literal.clone();
        overwrite(&mut changed, offset, replacement)?;
        assert!(read_bulk_annotations(&changed).is_err(), "offset {offset}");
    }
    let mut extra = literal.clone();
    extra.push(0);
    assert!(read_bulk_annotations(&extra).is_err());
    assert!(read_bulk_annotations(literal.get(..literal.len() - 1).ok_or("truncation")?).is_err());
    Ok(())
}

#[test]
fn impossible_child_counts_refuse_before_reading_fields() -> TestResult {
    let mut record_too_short = literal_collection();
    overwrite(&mut record_too_short, 24, &100_u32.to_le_bytes())?;
    overwrite(&mut record_too_short, 67, &f64::INFINITY.to_le_bytes())?;
    assert_eq!(
        read_bulk_annotations(&record_too_short),
        Err(BulkAnnotationError::Format)
    );

    let mut over_node_budget = record_too_short;
    let record_length = u32::try_from(over_node_budget.len() - HEADER.len() - 4)?;
    overwrite(&mut over_node_budget, 20, &record_length.to_le_bytes())?;
    overwrite(&mut over_node_budget, 24, &4_000_u32.to_le_bytes())?;
    assert_eq!(
        read_bulk_annotations(&over_node_budget),
        Err(BulkAnnotationError::Format)
    );
    Ok(())
}

#[test]
fn small_sr_keeps_its_existing_threshold() -> TestResult {
    let source = TidSource {
        study: "2.25.9171".to_owned(),
        series: "2.25.9172".to_owned(),
        sop_class: "1.2.840.10008.5.1.4.1.1.2".to_owned(),
        sop_instance: "2.25.9173".to_owned(),
    };
    let small = vec![length()?; BULK_START - 1];
    let bulk = vec![length()?; BULK_START];
    assert!(write_tid1500(&small, &source, "2.25.9174", "2.25.9175").is_some());
    assert!(write_tid1500(&bulk, &source, "2.25.9174", "2.25.9175").is_none());
    Ok(())
}

#[test]
fn bulk_coordinates_keep_the_finite_f64_range() -> TestResult {
    let source = TidSource {
        study: "2.25.9161".to_owned(),
        series: "2.25.9162".to_owned(),
        sop_class: "1.2.840.10008.5.1.4.1.1.2".to_owned(),
        sop_instance: "2.25.9163".to_owned(),
    };
    let mut root = length()?;
    let mut point_2d = node("SCOORD", "111030", "Image Region");
    point_2d.graphic = Some("POINT".to_owned());
    point_2d.points = Some(vec![vec![1.0, 2.0]]);
    let mut point_3d = node("SCOORD3D", "111030", "Image Region");
    point_3d.graphic = Some("POINT".to_owned());
    point_3d.frame_of_reference = Some("2.25.9164".to_owned());
    point_3d.points = Some(vec![vec![1.0, 2.0, 3.0]]);
    root.children.extend([point_2d.clone(), point_3d.clone()]);
    assert!(
        write_tid1500(
            std::slice::from_ref(&root),
            &source,
            "2.25.9165",
            "2.25.9166"
        )
        .is_some()
    );

    point_2d.points = Some(vec![vec![1.0e40, -1.0e40]]);
    point_3d.points = Some(vec![vec![f64::MAX, -f64::MAX, f64::from_bits(1)]]);
    root.children = vec![point_2d, point_3d];
    assert!(
        write_tid1500(
            std::slice::from_ref(&root),
            &source,
            "2.25.9165",
            "2.25.9166"
        )
        .is_none()
    );

    let mut items = vec![root];
    items.extend(std::iter::repeat_n(length()?, BULK_START - 3));
    assert_eq!(
        read_bulk_annotations(&write_bulk_annotations(&items)?)?,
        items
    );
    Ok(())
}

fn literal_nested_collection(depth: u32) -> Result<Vec<u8>, &'static str> {
    let mut child = Vec::<u8>::new();
    for level in (1..=depth).rev() {
        let children = u32::from(!child.is_empty());
        let presence = u16::from(level != 1);
        let mut body = children.to_le_bytes().to_vec();
        body.extend_from_slice(&presence.to_le_bytes());
        body.extend_from_slice(
            b"\x09\x00\x00\x00CONTAINER\x03\x00\x00\x00DCM\
              \x06\x00\x00\x00125007\x11\x00\x00\x00Measurement Group",
        );
        if level != 1 {
            body.extend_from_slice(b"\x08\x00\x00\x00CONTAINS");
        }
        body.extend_from_slice(&child);
        child = u32::try_from(body.len())
            .map_err(|_| "length")?
            .to_le_bytes()
            .to_vec();
        child.extend_from_slice(&body);
    }
    let mut document = HEADER.to_vec();
    overwrite(&mut document, 16, &(3_999 + depth).to_le_bytes())?;
    document.extend_from_slice(&child);
    for _ in 0..BULK_START - 1 {
        document.extend_from_slice(LENGTH_RECORD);
    }
    Ok(document)
}

#[test]
fn wire_depth_limit_accepts_64_and_refuses_65() -> TestResult {
    let valid = literal_nested_collection(64)?;
    let items = read_bulk_annotations(&valid)?;
    assert_eq!(items.len(), BULK_START);
    assert_eq!(write_bulk_annotations(&items)?, valid);

    let too_deep = literal_nested_collection(65)?;
    assert_eq!(
        read_bulk_annotations(&too_deep),
        Err(BulkAnnotationError::Limit)
    );
    Ok(())
}
