//! Per-annotation observation context in the Ocelli SR content tree.

use crate::documents::{CODE_GROUP, Concept, ContentItem};

const SCHEME: &str = "99OCELLI";
const LEGACY_SCHEME: &str = "OCELLI";
const RELATIONSHIP: &str = "HAS_OBS_CONTEXT";
const TOOL: &str = "tool";
const ENGINE: &str = "engine";
const ALGORITHM: &str = "algorithm";
const ALGORITHM_VERSION: &str = "algorithmVersion";
const OPERATOR: &str = "operator";

/// Identification of the algorithm that produced or assisted the annotation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AnnotationAlgorithm<'a> {
    pub name: &'a str,
    /// Absent when reading a legacy annotation that records only the name.
    /// The setter requires a version for new provenance.
    pub version: Option<&'a str>,
}

/// Provenance associated with one SR measurement group.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AnnotationProvenance<'a> {
    pub tool: &'a str,
    pub engine_version: &'a str,
    pub algorithm: Option<AnnotationAlgorithm<'a>>,
    pub operator: &'a str,
}

/// Why the local provenance could not be read or written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnnotationProvenanceError {
    /// The supplied item is not a DCM Measurement Group container.
    NotMeasurementGroup,
    /// Proposed metadata is empty, cannot round-trip, or lacks a required version.
    InvalidInput,
    /// Existing local context is ambiguous, incomplete, or incorrectly formed.
    MalformedContext,
}

impl core::fmt::Display for AnnotationProvenanceError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(match self {
            Self::NotMeasurementGroup => "annotation provenance requires a measurement group",
            Self::InvalidInput => "invalid annotation provenance values",
            Self::MalformedContext => "malformed or ambiguous annotation provenance context",
        })
    }
}

impl std::error::Error for AnnotationProvenanceError {}

pub(crate) fn valid_new_text(text: &str) -> bool {
    !text.is_empty() && text == text.trim() && !text.chars().any(char::is_control)
}

fn context_text(child: &ContentItem) -> Option<&str> {
    let ContentItem {
        value_type,
        relationship,
        concept,
        children,
        text: Some(text),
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
    } = child
    else {
        return None;
    };
    (value_type == "TEXT"
        && relationship.as_deref() == Some(RELATIONSHIP)
        && !concept.meaning.is_empty()
        && children.is_empty()
        && !text.trim().is_empty()
        // PS3.5 section 6.2 allows formatting controls in decoded UT.
        && text.chars().all(|ch| !ch.is_control() || matches!(ch, '\t' | '\n' | '\u{c}' | '\r')))
    .then_some(text.as_str())
}

/// Read the direct Ocelli context children of a DCM Measurement Group.
///
/// Returns `Ok(None)` when the group has no local provenance. A legacy
/// algorithm name may have no version. Both the current and legacy coding
/// scheme designators are accepted. Legacy UT formatting is preserved.
/// Ancestors and siblings are outside
/// the lookup scope.
///
/// # Errors
///
/// Returns an error for a different item type or malformed local context.
pub fn read_annotation_provenance(
    group: &ContentItem,
) -> Result<Option<AnnotationProvenance<'_>>, AnnotationProvenanceError> {
    use AnnotationProvenanceError::{MalformedContext, NotMeasurementGroup};

    if group.value_type != "CONTAINER"
        || group.concept.scheme != "DCM"
        || group.concept.value != CODE_GROUP
    {
        return Err(NotMeasurementGroup);
    }

    let mut tool = None;
    let mut engine_version = None;
    let mut algorithm_name = None;
    let mut version = None;
    let mut operator = None;
    for child in &group.children {
        if !matches!(child.concept.scheme.as_str(), SCHEME | LEGACY_SCHEME) {
            continue;
        }
        let field = match child.concept.value.as_str() {
            TOOL => &mut tool,
            ENGINE => &mut engine_version,
            ALGORITHM => &mut algorithm_name,
            ALGORITHM_VERSION => &mut version,
            OPERATOR => &mut operator,
            _ => continue,
        };
        let text = context_text(child).ok_or(MalformedContext)?;
        if field.replace(text).is_some() {
            return Err(MalformedContext);
        }
    }

    match (tool, engine_version, algorithm_name, version, operator) {
        (None, None, None, None, None) => Ok(None),
        (Some(tool), Some(engine_version), name, version, Some(operator))
            if name.is_some() || version.is_none() =>
        {
            Ok(Some(AnnotationProvenance {
                tool,
                engine_version,
                algorithm: name.map(|name| AnnotationAlgorithm { name, version }),
                operator,
            }))
        }
        _ => Err(MalformedContext),
    }
}

/// Set local provenance on a single measurement group.
///
/// Existing unrelated children retain their order. Use
/// [`crate::write_tid1500_groups`] or [`crate::write_bulk_annotations`] to
/// persist the complete tree.
///
/// # Errors
///
/// A wrong target, invalid input, or malformed existing context leaves the
/// group intact. An algorithm requires both its name and version.
pub fn set_annotation_provenance(
    group: &mut ContentItem,
    provenance: AnnotationProvenance<'_>,
) -> Result<(), AnnotationProvenanceError> {
    let algorithm = provenance.algorithm.map(|algorithm| algorithm.name);
    let algorithm_version = provenance.algorithm.and_then(|algorithm| algorithm.version);
    let fields = [
        (TOOL, "Tool", Some(provenance.tool)),
        (ENGINE, "Engine version", Some(provenance.engine_version)),
        (ALGORITHM, "Algorithm", algorithm),
        (ALGORITHM_VERSION, "Algorithm version", algorithm_version),
        (OPERATOR, "Operator", Some(provenance.operator)),
    ];
    if (algorithm.is_some() && algorithm_version.is_none())
        || fields
            .iter()
            .any(|(_, _, value)| value.is_some_and(|value| !valid_new_text(value)))
    {
        return Err(AnnotationProvenanceError::InvalidInput);
    }
    read_annotation_provenance(group)?;

    group.children.retain(|child| {
        !matches!(child.concept.scheme.as_str(), SCHEME | LEGACY_SCHEME)
            || !matches!(
                child.concept.value.as_str(),
                TOOL | ENGINE | ALGORITHM | ALGORITHM_VERSION | OPERATOR
            )
    });
    group.children.extend(
        fields
            .into_iter()
            .filter_map(|(code, meaning, value)| value.map(|text| text_item(code, meaning, text))),
    );
    Ok(())
}

fn text_item(code: &str, meaning: &str, text: &str) -> ContentItem {
    ContentItem {
        relationship: Some(RELATIONSHIP.to_owned()),
        value_type: "TEXT".to_owned(),
        concept: Concept {
            scheme: SCHEME.to_owned(),
            value: code.to_owned(),
            meaning: meaning.to_owned(),
        },
        children: Vec::new(),
        text: Some(text.to_owned()),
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
