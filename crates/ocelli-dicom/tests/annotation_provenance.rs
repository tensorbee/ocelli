//! Synthetic PS3.3 A.35.13.3.1.2 observation context in PS3.16 TID 1501
//! measurement groups, with literal F-094 local concepts and F-142 version.

use ocelli_dicom::{
    AnnotationAlgorithm, AnnotationProvenance, AnnotationProvenanceError, ContentItem,
    DocumentReference, ReportSource, read_annotation_provenance, read_bulk_annotations,
    read_tid1500_groups, set_annotation_provenance, write_bulk_annotations, write_tid1500_groups,
};
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;
const MANUAL: AnnotationProvenance<'static> = AnnotationProvenance {
    tool: "Règle",
    engine_version: "0.65",
    algorithm: None,
    operator: "Reader A",
};
const ASSISTED: AnnotationProvenance<'static> = AnnotationProvenance {
    tool: "Contour",
    engine_version: "0.66",
    algorithm: Some(AnnotationAlgorithm {
        name: "Outline",
        version: Some("2.1"),
    }),
    operator: "Reader B",
};

fn group(tracking: &str, source: &str, length: f64) -> serde_json::Result<ContentItem> {
    serde_json::from_value(json!({
        "relationship": null, "valueType": "CONTAINER",
        "concept": {"scheme": "DCM", "value": "125007", "meaning": "Measurement Group"},
        "children": [
            {
                "relationship": "HAS_OBS_CONTEXT", "valueType": "UIDREF",
                "concept": {"scheme": "DCM", "value": "112040", "meaning": "Tracking Unique Identifier"},
                "uid": tracking
            },
            {
                "relationship": "CONTAINS", "valueType": "NUM",
                "concept": {"scheme": "SCT", "value": "410668003", "meaning": "Length"},
                "number": length, "unit": "mm",
                "children": [{
                    "relationship": "INFERRED_FROM", "valueType": "SCOORD",
                    "concept": {"scheme": "DCM", "value": "111030", "meaning": "Image Region"},
                    "graphic": "POLYLINE", "points": [[1, 2], [1, 4]],
                    "children": [{
                        "relationship": "SELECTED_FROM", "valueType": "IMAGE",
                        "concept": {"scheme": "DCM", "value": "121324", "meaning": "Source Image"},
                        "sopClass": "1.2.840.10008.5.1.4.1.1.2", "sopInstance": source
                    }]
                }]
            }
        ]
    }))
}

fn context(
    scheme: &str,
    code: &str,
    meaning: &str,
    value: &str,
) -> serde_json::Result<ContentItem> {
    serde_json::from_value(json!({
        "relationship": "HAS_OBS_CONTEXT", "valueType": "TEXT",
        "concept": {"scheme": scheme, "value": code, "meaning": meaning},
        "text": value
    }))
}

#[test]
fn authors_manual_and_assisted_context() -> TestResult {
    let mut original = group("2.25.6501", "2.25.6511", 8.5)?;
    assert_eq!(read_annotation_provenance(&original)?, None);
    set_annotation_provenance(&mut original, MANUAL)?;
    assert_eq!(read_annotation_provenance(&original)?, Some(MANUAL));
    assert_eq!(
        original.children.get(2..).ok_or("provenance children")?,
        &[
            context("99OCELLI", "tool", "Tool", "Règle")?,
            context("99OCELLI", "engine", "Engine version", "0.65")?,
            context("99OCELLI", "operator", "Operator", "Reader A")?,
        ]
    );
    set_annotation_provenance(&mut original, ASSISTED)?;
    assert_eq!(read_annotation_provenance(&original)?, Some(ASSISTED));
    assert_eq!(
        original.children.get(2..).ok_or("provenance children")?,
        &[
            context("99OCELLI", "tool", "Tool", "Contour")?,
            context("99OCELLI", "engine", "Engine version", "0.66")?,
            context("99OCELLI", "algorithm", "Algorithm", "Outline")?,
            context("99OCELLI", "algorithmVersion", "Algorithm version", "2.1")?,
            context("99OCELLI", "operator", "Operator", "Reader B")?,
        ]
    );
    Ok(())
}

fn report_source() -> ReportSource {
    ReportSource {
        study: "2.25.6500".to_owned(),
        patient_name: String::new(),
        patient_id: String::new(),
        study_date: String::new(),
        study_time: String::new(),
        accession: String::new(),
        content_date: "20261223".to_owned(),
        content_time: "120000".to_owned(),
        evidence: ["2.25.6511", "2.25.6512", "2.25.6513"]
            .into_iter()
            .map(|sop_instance| DocumentReference {
                series: "2.25.6504".to_owned(),
                sop_class: "1.2.840.10008.5.1.4.1.1.2".to_owned(),
                sop_instance: sop_instance.to_owned(),
            })
            .collect(),
        predecessors: Vec::new(),
    }
}

fn part10(groups: &[ContentItem], sop: &str) -> Result<Vec<ContentItem>, &'static str> {
    let bytes = write_tid1500_groups(groups, &report_source(), "2.25.6505", sop)
        .ok_or("expected a Part 10 report")?;
    let read = read_tid1500_groups(&bytes).ok_or("expected a readable report")?;
    assert_eq!(read.unread, 0);
    Ok(read.groups)
}

#[test]
fn part10_keeps_context_with_tracking_uid_after_edit() -> TestResult {
    let mut a = group("2.25.6501", "2.25.6511", 8.5)?;
    let mut b = group("2.25.6502", "2.25.6512", 3.5)?;
    let old = group("2.25.6503", "2.25.6513", 2.5)?;
    set_annotation_provenance(&mut a, MANUAL)?;
    set_annotation_provenance(&mut b, ASSISTED)?;
    let original = [a, b, old];
    let mut restored = part10(&original, "2.25.6521")?;
    assert_eq!(restored, original);

    let edited = AnnotationProvenance {
        operator: "Reader C",
        ..ASSISTED
    };
    restored.reverse();
    let selected = restored
        .iter_mut()
        .find(|group| {
            group.children.first().and_then(|item| item.uid.as_deref()) == Some("2.25.6502")
        })
        .ok_or("selected group")?;
    selected
        .children
        .get_mut(1)
        .ok_or("selected measurement")?
        .number = Some(4.5);
    set_annotation_provenance(selected, edited)?;
    let resaved = part10(&restored, "2.25.6522")?;
    assert_eq!(resaved, restored);
    assert_eq!(resaved.first(), Some(&original[2]));
    assert_eq!(resaved.get(2), Some(&original[0]));
    for group in &resaved {
        let expected = match group.children.first().and_then(|item| item.uid.as_deref()) {
            Some("2.25.6501") => Some(MANUAL),
            Some("2.25.6502") => Some(edited),
            Some("2.25.6503") => None,
            _ => return Err("unexpected tracking UID".into()),
        };
        assert_eq!(read_annotation_provenance(group)?, expected);
    }
    Ok(())
}

#[test]
fn legacy_json_and_versioned_bulk_keep_local_context() -> TestResult {
    let mut old = group("2.25.6501", "2.25.6511", 8.5)?;
    old.children.extend([
        context("OCELLI", "tool", "Tool", "  Old contour")?,
        context("OCELLI", "engine", "Engine version", "0.35")?,
        context("OCELLI", "algorithm", "Algorithm", "Outline\nLegacy")?,
        context("OCELLI", "operator", "Operator", "Reader A")?,
    ]);
    let read_legacy = part10(core::slice::from_ref(&old), "2.25.6523")?;
    assert_eq!(read_legacy.as_slice(), core::slice::from_ref(&old));
    assert_eq!(
        read_annotation_provenance(read_legacy.first().ok_or("legacy Part 10 group")?)?
            .and_then(|provenance| provenance.algorithm)
            .map(|algorithm| algorithm.name),
        Some("Outline\nLegacy")
    );
    let mut new = group("2.25.6502", "2.25.6512", 3.5)?;
    set_annotation_provenance(&mut new, ASSISTED)?;
    // The two groups occupy 19 nodes. Independent TEXT roots bring the
    // collection to exactly 4,000 nodes.
    let mut extra = context("99SYNTHETIC", "extra", "Extra", "fixture")?;
    extra.relationship = None;
    let mut roots = vec![old, new];
    roots.resize(3_983, extra);
    let legacy_json: Vec<ContentItem> = serde_json::from_slice(&serde_json::to_vec(&roots)?)?;
    assert_eq!(legacy_json, roots);
    let mut decoded = read_bulk_annotations(&write_bulk_annotations(&legacy_json)?)?;
    assert_eq!(decoded, roots);
    assert_eq!(
        read_annotation_provenance(decoded.first().ok_or("legacy group")?)?,
        Some(AnnotationProvenance {
            tool: "  Old contour",
            engine_version: "0.35",
            algorithm: Some(AnnotationAlgorithm {
                name: "Outline\nLegacy",
                version: None
            }),
            operator: "Reader A",
        })
    );
    assert_eq!(
        read_annotation_provenance(decoded.get(1).ok_or("assisted group")?)?,
        Some(ASSISTED)
    );
    let migrated = decoded.first_mut().ok_or("legacy group")?;
    set_annotation_provenance(migrated, ASSISTED)?;
    assert!(
        migrated
            .children
            .iter()
            .all(|child| child.concept.scheme != "OCELLI")
    );
    assert_eq!(read_annotation_provenance(migrated)?, Some(ASSISTED));
    Ok(())
}

#[test]
fn refused_updates_leave_the_group_intact() -> TestResult {
    let mut original = group("2.25.6501", "2.25.6511", 8.5)?;
    original
        .children
        .push(context("99SYNTHETIC", "tool", "Foreign tool", "other")?);
    original
        .children
        .get_mut(1)
        .ok_or("measurement")?
        .children
        .push(context("OCELLI", "operator", "Operator", "child")?);
    let before = original.clone();
    set_annotation_provenance(&mut original, ASSISTED)?;
    let assisted = original.clone();
    let missing_version = AnnotationProvenance {
        algorithm: Some(AnnotationAlgorithm {
            name: "Outline",
            version: None,
        }),
        ..ASSISTED
    };
    assert_eq!(
        set_annotation_provenance(&mut original, missing_version),
        Err(AnnotationProvenanceError::InvalidInput)
    );
    assert_eq!(
        set_annotation_provenance(
            &mut original,
            AnnotationProvenance {
                operator: "Reader A ",
                ..MANUAL
            }
        ),
        Err(AnnotationProvenanceError::InvalidInput)
    );
    assert_eq!(original, assisted);
    set_annotation_provenance(&mut original, ASSISTED)?;
    assert_eq!(original, assisted);

    for malformed in [context("OCELLI", "operator", "Duplicate", "second")?, {
        let mut misplaced = context("OCELLI", "operator", "Operator", "wrong")?;
        misplaced.relationship = Some("CONTAINS".to_owned());
        misplaced
    }] {
        let mut invalid = assisted.clone();
        invalid.children.push(malformed);
        let intact = invalid.clone();
        assert_eq!(
            read_annotation_provenance(&invalid),
            Err(AnnotationProvenanceError::MalformedContext)
        );
        assert_eq!(
            set_annotation_provenance(&mut invalid, MANUAL),
            Err(AnnotationProvenanceError::MalformedContext)
        );
        assert_eq!(invalid, intact);
    }

    set_annotation_provenance(&mut original, MANUAL)?;
    assert_eq!(read_annotation_provenance(&original)?, Some(MANUAL));
    assert!(original.children.starts_with(&before.children));
    assert_eq!(original.children.len(), before.children.len() + 3);
    assert_eq!(
        set_annotation_provenance(original.children.get_mut(1).ok_or("measurement")?, MANUAL),
        Err(AnnotationProvenanceError::NotMeasurementGroup)
    );
    Ok(())
}
