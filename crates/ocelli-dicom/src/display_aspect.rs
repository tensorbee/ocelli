//! Strict remote 2D display evidence, PS3.3 10.7.1.3 and C.7.6.16.2.1.
//!
//! This uses the shared functional-group resolver, not the local preview's
//! deliberately different legacy numeric admission policy. Detector evidence
//! never authorizes patient measurements. Pixel Aspect Ratio is not supported.

use crate::{
    DuplicateSources, FramePresentationError, FunctionalGroupSource, MetadataElement,
    MetadataValue, MultiframeMetadata, TopLevelFallback, parse_decimal_string,
};
use dicom_core::{Tag, VR};

/// Effective source, without retaining source text or claiming calibration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayAspectSource {
    /// Pixel Spacing at the winning functional-group source.
    PixelSpacing(FunctionalGroupSource),
    /// Top-level detector-plane Imager Pixel Spacing.
    ImagerPixelSpacing,
    /// Neither supported spacing attribute is present.
    AssumedSquare,
}

/// Display disposition. Every non-usable disposition supplies unit steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayAspectStatus {
    /// A positive finite pair, not proof of patient calibration.
    Usable,
    /// Present evidence cannot supply an admitted pair.
    Unavailable,
    /// DICOM permits zero on the corresponding singleton axis.
    SingletonUnavailable,
    /// No supported evidence, including a PAR-only source.
    AssumedSquare,
}

/// Small borrowed-source result, with no allocation or retained text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameDisplayAspect {
    /// Effective row step, or explicit unit fallback.
    pub row_step: f64,
    /// Effective column step, or explicit unit fallback.
    pub column_step: f64,
    /// Evidence source. Imager spacing remains detector-only.
    pub source: DisplayAspectSource,
    /// Admission disposition, separate from source and calibration.
    pub status: DisplayAspectStatus,
    /// Lower-priority Pixel Spacing declarations retained by resolution.
    pub duplicates: DuplicateSources,
}

/// Resolve spacing for one actual frame without parsing source bytes again.
///
/// Present bad Pixel Spacing never falls through to Imager or another source.
/// PS3.3 10.7.1.3 orders row before column and permits singleton-axis zero.
/// No division, ratio normalization or patient-plane transform occurs here.
///
/// # Errors
/// Structural functional-group/frame failures and malformed dimensions are
/// [`FramePresentationError::Attribute`]. Bad spacing is an unavailable result.
pub fn frame_display_aspect(
    multi: &MultiframeMetadata<'_>,
    frame: usize,
) -> Result<FrameDisplayAspect, FramePresentationError> {
    let rows = dimension(multi, Tag(0x0028, 0x0010))?;
    let columns = dimension(multi, Tag(0x0028, 0x0011))?;
    let resolved = multi.resolve(
        frame,
        Tag(0x0028, 0x9110),
        Tag(0x0028, 0x0030),
        TopLevelFallback::Allowed,
    )?;
    let (element, source, duplicates) = if let Some(found) = resolved {
        (
            Some(found.element()),
            DisplayAspectSource::PixelSpacing(found.source()),
            found.duplicate_sources(),
        )
    } else {
        match multi.metadata().get(Tag(0x0018, 0x1164)) {
            Some(element) => (
                Some(element),
                DisplayAspectSource::ImagerPixelSpacing,
                DuplicateSources::default(),
            ),
            None => (
                None,
                DisplayAspectSource::AssumedSquare,
                DuplicateSources::default(),
            ),
        }
    };
    let mut result = FrameDisplayAspect {
        row_step: 1.0,
        column_step: 1.0,
        source,
        status: DisplayAspectStatus::AssumedSquare,
        duplicates,
    };
    let Some(element) = element else {
        return Ok(result);
    };
    result.status = DisplayAspectStatus::Unavailable;
    if let Some((row, column)) = pair(element) {
        if row > 0.0 && column > 0.0 {
            result.row_step = row;
            result.column_step = column;
            result.status = DisplayAspectStatus::Usable;
        } else if row >= 0.0
            && column >= 0.0
            && (row != 0.0 || rows == 1)
            && (column != 0.0 || columns == 1)
        {
            result.status = DisplayAspectStatus::SingletonUnavailable;
        }
    }
    Ok(result)
}

fn dimension(multi: &MultiframeMetadata<'_>, tag: Tag) -> Result<u16, FramePresentationError> {
    let element = multi
        .metadata()
        .get(tag)
        .ok_or(FramePresentationError::Attribute)?;
    if element.vr() == VR::US
        && let MetadataValue::Unsigned16(values) = element.value()
        && let [value] = values.as_slice()
        && *value > 0
    {
        return Ok(*value);
    }
    Err(FramePresentationError::Attribute)
}

fn pair(element: &MetadataElement) -> Option<(f64, f64)> {
    if element.vr() != VR::DS {
        return None;
    }
    let MetadataValue::Text(values) = element.value() else {
        return None;
    };
    let [row, column] = values.as_slice() else {
        return None;
    };
    Some((parse_decimal_string(row)?, parse_decimal_string(column)?))
}
