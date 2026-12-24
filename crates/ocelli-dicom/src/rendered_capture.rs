//! Bounded DICOM identity projection for an explicit rendered export.

use crate::{ExpectedInstanceIdentity, ParsedDicom, requested_instance_identity};
use dicom_core::{Tag, VR};
use dicom_object::DefaultDicomObject;
use serde::Serialize;

const STUDY: Tag = Tag(0x0020, 0x000d);
const SERIES: Tag = Tag(0x0020, 0x000e);
const INSTANCE: Tag = Tag(0x0008, 0x0018);
const SOP_CLASS: Tag = Tag(0x0008, 0x0016);
const MAX_VOLUME_REFERENCES: usize = 4096;

// A slice can hold three admitted UIDs and a study UID for its identity
// check. The first slice also supplies at most these Type 2 text lengths.
const SLICE_UID_BYTES: usize = 4 * 64;
const SLICE_UID_SCRATCH_BYTES: usize = 6 * 64;
const FIRST_SLICE_TEXT_BYTES: usize = 772 + 256 + 8 + 16 + 8 + 16 + 772 + 64 + 64;

fn capture_text(object: &DefaultDicomObject, tag: Tag, vr: VR, max_bytes: usize) -> Option<String> {
    let Some(element) = object.element_opt(tag).ok()? else {
        return Some(String::new());
    };
    let count = element.value().multiplicity();
    if element.vr() != vr || count > 1 {
        return None;
    }
    if count == 0 {
        return Some(String::new());
    }
    let raw = element.to_str().ok()?;
    let value = match vr {
        VR::UI => raw.trim_end_matches(char::from(0)),
        _ => raw.trim_end_matches(' '),
    };
    if value.len() > max_bytes || value.chars().any(char::is_control) {
        return None;
    }
    Some(value.to_owned())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StudyIdentity {
    patient_name: String,
    patient_id: String,
    patient_birth_date: String,
    patient_sex: String,
    study_date: String,
    study_time: String,
    referring_physician_name: String,
    study_id: String,
    accession: String,
}

impl StudyIdentity {
    fn read(object: &DefaultDicomObject) -> Option<Self> {
        let get = |tag, vr, max| capture_text(object, tag, vr, max);
        Some(Self {
            patient_name: get(Tag(0x0010, 0x0010), VR::PN, 772)?,
            patient_id: get(Tag(0x0010, 0x0020), VR::LO, 256)?,
            patient_birth_date: get(Tag(0x0010, 0x0030), VR::DA, 8)?,
            patient_sex: get(Tag(0x0010, 0x0040), VR::CS, 16)?,
            study_date: get(Tag(0x0008, 0x0020), VR::DA, 8)?,
            study_time: get(Tag(0x0008, 0x0030), VR::TM, 16)?,
            referring_physician_name: get(Tag(0x0008, 0x0090), VR::PN, 772)?,
            study_id: get(Tag(0x0020, 0x0010), VR::SH, 64)?,
            accession: get(Tag(0x0008, 0x0050), VR::SH, 64)?,
        })
    }

    fn heap_bytes(&self) -> usize {
        [
            &self.patient_name,
            &self.patient_id,
            &self.patient_birth_date,
            &self.patient_sex,
            &self.study_date,
            &self.study_time,
            &self.referring_physician_name,
            &self.study_id,
            &self.accession,
        ]
        .into_iter()
        .map(String::capacity)
        .sum()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CaptureReference {
    series: String,
    sop_class: String,
    instance: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    referenced_frame: Option<u32>,
}

impl CaptureReference {
    fn read(
        object: &DefaultDicomObject,
        source: ExpectedInstanceIdentity,
        referenced_frame: Option<u32>,
    ) -> Option<Self> {
        let class = capture_text(object, SOP_CLASS, VR::UI, 64)?;
        if class.is_empty()
            || class
                != object
                    .meta()
                    .media_storage_sop_class_uid()
                    .trim_end_matches(char::from(0))
            || source.instance_uid
                != object
                    .meta()
                    .media_storage_sop_instance_uid()
                    .trim_end_matches(char::from(0))
        {
            return None;
        }
        Some(Self {
            series: source.series_uid,
            sop_class: class,
            instance: source.instance_uid,
            referenced_frame,
        })
    }

    fn heap_bytes(&self) -> usize {
        self.series.capacity() + self.sop_class.capacity() + self.instance.capacity()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CaptureProvenance<'a> {
    source_study: &'a str,
    sources: &'a [CaptureReference],
    identity: &'a StudyIdentity,
}

/// Project the exact retained frame's identity and PS3.3 C.7.1.1/C.7.2.1
/// fields for an explicit export. No metadata table or pixel data is copied.
pub fn rendered_capture_provenance_json(
    parsed: &ParsedDicom,
    expected: &ExpectedInstanceIdentity,
    frame: u32,
    frames: u32,
) -> Option<String> {
    if frame >= frames {
        return None;
    }
    let object = parsed.object();
    let source = requested_instance_identity(object, expected).ok()?;
    let study = source.study_uid.clone();
    let reference = CaptureReference::read(object, source, (frames > 1).then_some(frame + 1))?;
    let identity = StudyIdentity::read(object)?;
    let json = serde_json::to_string(&CaptureProvenance {
        source_study: &study,
        sources: std::slice::from_ref(&reference),
        identity: &identity,
    })
    .ok()?;
    (json.len() <= 4096).then_some(json)
}

/// Source references in the exact spatial order used to assemble one volume.
/// The study context is the first admitted slice's ordinary Type 2 fields.
pub struct VolumeCaptureSources {
    study: String,
    series: String,
    references: Vec<CaptureReference>,
    identity: StudyIdentity,
    heap_bytes: usize,
}

impl VolumeCaptureSources {
    /// Upper bound reserved for capture metadata before lower-priority
    /// callers admit their own optional metadata for the same volume.
    #[must_use]
    pub fn reservation_bytes(slices: usize) -> usize {
        if slices == 0 || slices > MAX_VOLUME_REFERENCES {
            return 0;
        }
        slices * (size_of::<CaptureReference>() + SLICE_UID_BYTES)
            + FIRST_SLICE_TEXT_BYTES
            + SLICE_UID_SCRATCH_BYTES
    }

    /// Start a provenance set with the first admitted single-frame slice.
    pub fn start(parsed: &ParsedDicom, slices: usize, budget: usize) -> Option<Self> {
        if slices == 0
            || slices > MAX_VOLUME_REFERENCES
            || slices * size_of::<CaptureReference>()
                + FIRST_SLICE_TEXT_BYTES
                + SLICE_UID_BYTES
                + 64
                > budget
        {
            return None;
        }
        let object = parsed.object();
        let source = volume_source_identity(object)?;
        let study = source.study_uid.clone();
        let series = source.series_uid.clone();
        let reference = CaptureReference::read(object, source, None)?;
        let identity = StudyIdentity::read(object)?;
        let mut references = Vec::new();
        references.try_reserve_exact(slices).ok()?;
        let heap_bytes = study.capacity()
            + series.capacity()
            + identity.heap_bytes()
            + references.capacity() * size_of::<CaptureReference>()
            + reference.heap_bytes();
        if heap_bytes > budget {
            return None;
        }
        references.push(reference);
        Some(Self {
            study,
            series,
            references,
            identity,
            heap_bytes,
        })
    }

    /// Retain the next admitted slice. A different study or series invalidates
    /// the capture set rather than inventing a common identity.
    pub fn push(&mut self, parsed: &ParsedDicom, budget: usize) -> Option<()> {
        if self.references.len() == self.references.capacity()
            || self.references.len() == MAX_VOLUME_REFERENCES
            || budget.saturating_sub(self.heap_bytes) < SLICE_UID_SCRATCH_BYTES
        {
            return None;
        }
        let object = parsed.object();
        let source = volume_source_identity(object)?;
        if source.study_uid != self.study || source.series_uid != self.series {
            return None;
        }
        let reference = CaptureReference::read(object, source, None)?;
        self.heap_bytes += reference.heap_bytes();
        self.references.push(reference);
        Some(())
    }

    /// The actual allocations retained beside the voxel store.
    pub fn heap_bytes(&self) -> usize {
        self.heap_bytes
    }

    /// Export one acquired slice, or every admitted slice for a derived view.
    pub fn provenance_json(&self, acquired: Option<usize>) -> Option<String> {
        let references = if let Some(slice) = acquired {
            std::slice::from_ref(self.references.get(slice)?)
        } else {
            &self.references
        };
        let json = serde_json::to_string(&CaptureProvenance {
            source_study: &self.study,
            sources: references,
            identity: &self.identity,
        })
        .ok()?;
        (json.len() <= 1024 * 1024).then_some(json)
    }
}

fn volume_source_identity(object: &DefaultDicomObject) -> Option<ExpectedInstanceIdentity> {
    ExpectedInstanceIdentity::try_new(
        &capture_text(object, STUDY, VR::UI, 64)?,
        &capture_text(object, SERIES, VR::UI, 64)?,
        &capture_text(object, INSTANCE, VR::UI, 64)?,
    )
    .ok()
}
