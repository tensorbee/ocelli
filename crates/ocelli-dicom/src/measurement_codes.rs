//! Typed codes for authoring physical measurements in DICOM SR.

use crate::documents::{Concept, ContentItem};

pub(crate) const UCUM: &str = "UCUM";

/// SNOMED CT measurement names from DICOM PS3.16 CIDs 7470, 7471 and 7472.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeasurementConcept {
    Length,
    Area,
    Volume,
}

impl MeasurementConcept {
    /// The DICOM coding scheme, code value and code meaning.
    #[must_use]
    pub const fn code(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Length => ("SCT", "410668003", "Length"),
            Self::Area => ("SCT", "42798000", "Area"),
            Self::Volume => ("SCT", "118565006", "Volume"),
        }
    }
}

/// UCUM geometric units from DICOM PS3.16 CIDs 7460, 7461 and 7462.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeasurementUnit {
    Centimeter,
    Millimeter,
    Micrometer,
    SquareCentimeter,
    SquareMillimeter,
    SquareMicrometer,
    CubicDecimeter,
    CubicCentimeter,
    CubicMillimeter,
    CubicMicrometer,
}

impl MeasurementUnit {
    /// The DICOM coding scheme, case-sensitive UCUM code and code meaning.
    #[must_use]
    pub const fn code(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Centimeter => (UCUM, "cm", "cm"),
            Self::Millimeter => (UCUM, "mm", "mm"),
            Self::Micrometer => (UCUM, "um", "um"),
            Self::SquareCentimeter => (UCUM, "cm2", "square centimeter"),
            Self::SquareMillimeter => (UCUM, "mm2", "square millimeter"),
            Self::SquareMicrometer => (UCUM, "um2", "square micrometer"),
            Self::CubicDecimeter => (UCUM, "dm3", "cubic decimeter"),
            Self::CubicCentimeter => (UCUM, "cm3", "cubic centimeter"),
            Self::CubicMillimeter => (UCUM, "mm3", "cubic millimeter"),
            Self::CubicMicrometer => (UCUM, "um3", "cubic micrometer"),
        }
    }

    const fn dimension(self) -> MeasurementConcept {
        match self {
            Self::Centimeter | Self::Millimeter | Self::Micrometer => MeasurementConcept::Length,
            Self::SquareCentimeter | Self::SquareMillimeter | Self::SquareMicrometer => {
                MeasurementConcept::Area
            }
            Self::CubicDecimeter
            | Self::CubicCentimeter
            | Self::CubicMillimeter
            | Self::CubicMicrometer => MeasurementConcept::Volume,
        }
    }
}

/// Author a NUM content item with a compatible SCT concept and UCUM unit.
///
/// The value is already expressed in the requested unit. A nonfinite value
/// or dimension mismatch returns `None`. Template-specific constraints and
/// source references belong to the report that contains this item.
#[must_use]
pub fn measurement_item(
    concept: MeasurementConcept,
    unit: MeasurementUnit,
    value: f64,
) -> Option<ContentItem> {
    if !value.is_finite() || unit.dimension() != concept {
        return None;
    }

    let (scheme, code, meaning) = concept.code();
    let (_, unit_code, unit_meaning) = unit.code();
    Some(ContentItem {
        relationship: None,
        value_type: "NUM".to_owned(),
        concept: Concept {
            scheme: scheme.to_owned(),
            value: code.to_owned(),
            meaning: meaning.to_owned(),
        },
        children: Vec::new(),
        text: None,
        number: Some(value),
        unit: Some(unit_code.to_owned()),
        unit_meaning: Some(unit_meaning.to_owned()),
        unit_version: None,
        code: None,
        uid: None,
        sop_class: None,
        sop_instance: None,
        frame: None,
        graphic: None,
        points: None,
        frame_of_reference: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_matches_dicom_context_groups() {
        use MeasurementConcept::{Area, Length, Volume};
        use MeasurementUnit::*;

        assert_eq!(Length.code(), ("SCT", "410668003", "Length"));
        assert_eq!(Area.code(), ("SCT", "42798000", "Area"));
        assert_eq!(Volume.code(), ("SCT", "118565006", "Volume"));

        for (unit, code, meaning, concept) in [
            (Centimeter, "cm", "cm", Length),
            (Millimeter, "mm", "mm", Length),
            (Micrometer, "um", "um", Length),
            (SquareCentimeter, "cm2", "square centimeter", Area),
            (SquareMillimeter, "mm2", "square millimeter", Area),
            (SquareMicrometer, "um2", "square micrometer", Area),
            (CubicDecimeter, "dm3", "cubic decimeter", Volume),
            (CubicCentimeter, "cm3", "cubic centimeter", Volume),
            (CubicMillimeter, "mm3", "cubic millimeter", Volume),
            (CubicMicrometer, "um3", "cubic micrometer", Volume),
        ] {
            assert_eq!(unit.code(), ("UCUM", code, meaning));
            for candidate in [Length, Area, Volume] {
                let item = measurement_item(candidate, unit, 7.0);
                assert_eq!(item.is_some(), candidate == concept);
                if let Some(item) = item {
                    assert_eq!(item.unit.as_deref(), Some(code));
                    assert_eq!(item.unit_meaning.as_deref(), Some(meaning));
                    assert_eq!(item.number, Some(7.0));
                }
            }
        }
        for value in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            assert!(measurement_item(Length, Millimeter, value).is_none());
        }
    }
}
