//! Ocelli's DICOM document codec.
//!
//! One bounded Part 10 reader and writer for the three document families this
//! package owns: TID 1500 measurement reports, TID 2010 key objects and
//! Secondary Capture. The TypeScript surface carries the logical inputs. This
//! module owns the envelope, the content tree and the validation.
//!
//! The reader reuses `crate::parse`'s Part 10 envelope, bounded deflate
//! adaptation and structural preflight, then walks the validated raw bytes so
//! a string is decoded in the file's own Specific Character Set, PS3.3
//! C.12.1.1.2. A set this reader does not decode is reported unread rather
//! than guessed. The writer builds a `dicom-object` data set and writes it
//! through the same dicom-rs file meta and data-set machinery as the rest of
//! the crate, in Explicit VR Little Endian.
//!
//! Pixels never enter the JSON surface. A capture's raster is passed and
//! returned as bytes beside the metadata.

use dicom_core::{DataElement, DicomValue, Length, PrimitiveValue, Tag, VR};
use dicom_encoding::text::{SpecificCharacterSet, TextCodec as DicomTextCodec};
use dicom_encoding::transfer_syntax::TransferSyntaxIndex;
use dicom_object::{FileMetaTableBuilder, InMemDicomObject};
use dicom_transfer_syntax_registry::TransferSyntaxRegistry;
use serde::{Deserialize, Serialize};

use crate::parse::{DispatchPath, adapt_document};

const IMPLEMENTATION_CLASS: &str = "2.25.181940322218151432116404530960524932737";
const IMPLEMENTATION_VERSION: &str = "OCELLI_0_1";
const EXPLICIT_LITTLE: &str = "1.2.840.10008.1.2.1";

const SOP_TID1500: &str = "1.2.840.10008.5.1.4.1.1.88.34";
const SOP_TID2010: &str = "1.2.840.10008.5.1.4.1.1.88.59";
const SOP_SECONDARY_CAPTURE: &str = "1.2.840.10008.5.1.4.1.1.7";

const TEMPLATE_TID1500: &str = "1500";
const TEMPLATE_TID2010: &str = "2010";
const CODE_REPORT_TITLE: &str = "126000";
const CODE_MEASUREMENTS: &str = "126010";
pub(crate) const CODE_GROUP: &str = "125007";
const CODE_KEY_TITLE: &str = "113000";
const CODE_KEY_DESCRIPTION: &str = "113012";
const CODE_DEVICE_TYPE: &str = "121005";
const CODE_DEVICE: &str = "121007";
const CODE_DEVICE_UID: &str = "121012";
const CODE_DEVICE_NAME: &str = "121013";
const CODE_PERSON_OBSERVER: &str = "121008";
const CODE_LANGUAGE: &str = "121049";
const CODE_LANGUAGE_COUNTRY: &str = "121046";
const CODE_PROCEDURE: &str = "121058";
const CODE_IMAGE_LIBRARY: &str = "111028";
const CODE_IMAGE_LIBRARY_GROUP: &str = "126200";
const DEVICE_OBSERVER: &str = "2.25.273392777930776228441174147069498315568";
const MANUFACTURER: &str = "Ocelli";

/// The largest basic Secondary Capture raster the codec will write.
///
/// The legacy writer had no `MAX_CAPTURE_PIXELS`; 64 MiB is the largest
/// `u16`-shaped raster a consumer is expected to carry, and it keeps the
/// raster inside one Wasm memory copy.
const DOCUMENT_BASIC_PIXELS_MAX: usize = 64 * 1024 * 1024;

/// Headroom for every non-pixel element a document writer can produce.
///
/// A basic capture at `DOCUMENT_BASIC_PIXELS_MAX` carries about five hundred
/// bytes of image-module attributes. The other documents carry no raster, so
/// their content is far below this figure. One MiB leaves room for the
/// largest content tree and any charset element beside it.
const DOCUMENT_DATASET_HEADROOM: usize = 1024 * 1024;

/// The largest decoded data set the document codec will materialise.
///
/// A rendered capture may hold `MAX_CAPTURE_PIXELS` three-channel bytes,
/// 25,165,824, so the cap must exceed that. A basic capture may hold
/// `DOCUMENT_BASIC_PIXELS_MAX`, so the cap must exceed that too, with room
/// for the elements beside the raster. The value is this build's decision,
/// PS3.5 A.5 sets none, and a deflated stream that grows past it is refused
/// before the vector does.
const DOCUMENT_DATASET_MAX: usize = DOCUMENT_BASIC_PIXELS_MAX + DOCUMENT_DATASET_HEADROOM;

/// Headroom for the Part 10 preamble and File Meta Information.
///
/// The File Meta Information group is a few hundred bytes. One MiB keeps the
/// written file inside the same ceiling the TypeScript reader applies before
/// a view crosses into Wasm.
const DOCUMENT_FILE_HEADROOM: usize = 1024 * 1024;

/// The largest Part 10 file a document writer will produce.
///
/// A writer that would exceed this refuses rather than returning bytes its
/// own reader would refuse. `DOCUMENT_INPUT_MAX_BYTES` in
/// `packages/core/src/document-codec.ts` is the same figure.
const DOCUMENT_FILE_MAX: usize = DOCUMENT_DATASET_MAX + DOCUMENT_FILE_HEADROOM;

const MEASUREMENT_ITEM_LIMIT: usize = 4000;
const MAX_CAPTURE_PIXELS: usize = 8_388_608;
const MAX_SOURCE_REFERENCES: usize = 65_535;
const MAX_IS: i64 = 2_147_483_647;
const MAX_SHORT_VR_BYTES: usize = 65_534;

/// PS3.5 6.2: a DS value is at most 16 bytes.
const DS_MAX_CHARS: usize = 16;

/// Aggregate element and item bounds for the raw reader.
///
/// The decoded data set is already bounded to `DOCUMENT_DATASET_MAX`, but a
/// 64 MiB data set of eight-byte empty elements would still materialise
/// millions of heap nodes before any content limit applies. These bounds are
/// aggregate over the whole file and are charged before each push.
///
/// A Key Object Selection with `MAX_SOURCE_REFERENCES` references needs about
/// twelve elements and four items per reference, counting the evidence
/// hierarchy. A TID 1500 report with `MEASUREMENT_ITEM_LIMIT` content nodes
/// needs about sixteen elements and eight items per node, counting every
/// nested code and value sequence. The sums below leave headroom for both.
const DOCUMENT_ELEMENT_LIMIT: usize = MEASUREMENT_ITEM_LIMIT * 16 + MAX_SOURCE_REFERENCES * 16;
const DOCUMENT_ITEM_LIMIT: usize = MEASUREMENT_ITEM_LIMIT * 8 + MAX_SOURCE_REFERENCES * 4;

const TAG_SPECIFIC_CHARACTER_SET: Tag = Tag(0x0008, 0x0005);
const TAG_IMAGE_TYPE: Tag = Tag(0x0008, 0x0008);
const TAG_SOP_CLASS: Tag = Tag(0x0008, 0x0016);
const TAG_SOP_INSTANCE: Tag = Tag(0x0008, 0x0018);
const TAG_STUDY_DATE: Tag = Tag(0x0008, 0x0020);
const TAG_CONTENT_DATE: Tag = Tag(0x0008, 0x0023);
const TAG_STUDY_TIME: Tag = Tag(0x0008, 0x0030);
const TAG_CONTENT_TIME: Tag = Tag(0x0008, 0x0033);
const TAG_ACCESSION: Tag = Tag(0x0008, 0x0050);
const TAG_MODALITY: Tag = Tag(0x0008, 0x0060);
const TAG_CONVERSION_TYPE: Tag = Tag(0x0008, 0x0064);
const TAG_MANUFACTURER: Tag = Tag(0x0008, 0x0070);
const TAG_REFERRING_PHYSICIAN: Tag = Tag(0x0008, 0x0090);
const TAG_CODE_VALUE: Tag = Tag(0x0008, 0x0100);
const TAG_CODING_SCHEME: Tag = Tag(0x0008, 0x0102);
const TAG_CODING_SCHEME_VERSION: Tag = Tag(0x0008, 0x0103);
const TAG_CODE_MEANING: Tag = Tag(0x0008, 0x0104);
const TAG_MAPPING_RESOURCE: Tag = Tag(0x0008, 0x0105);
const TAG_CODING_SCHEME_IDENTIFICATION: Tag = Tag(0x0008, 0x0110);
const TAG_CODING_SCHEME_NAME: Tag = Tag(0x0008, 0x0115);
const TAG_CODING_SCHEME_ORGANIZATION: Tag = Tag(0x0008, 0x0116);
const TAG_REFERENCED_PERFORMED_STEP: Tag = Tag(0x0008, 0x1111);
const TAG_REFERENCED_SERIES_SEQUENCE: Tag = Tag(0x0008, 0x1115);
const TAG_REFERENCED_SOP_CLASS: Tag = Tag(0x0008, 0x1150);
const TAG_REFERENCED_SOP_INSTANCE: Tag = Tag(0x0008, 0x1155);
const TAG_REFERENCED_FRAME_NUMBER: Tag = Tag(0x0008, 0x1160);
const TAG_REFERENCED_SOP_SEQUENCE: Tag = Tag(0x0008, 0x1199);
const TAG_SOURCE_IMAGE_SEQUENCE: Tag = Tag(0x0008, 0x2112);
const TAG_PATIENT_NAME: Tag = Tag(0x0010, 0x0010);
const TAG_PATIENT_ID: Tag = Tag(0x0010, 0x0020);
const TAG_PATIENT_BIRTH_DATE: Tag = Tag(0x0010, 0x0030);
const TAG_PATIENT_SEX: Tag = Tag(0x0010, 0x0040);
const TAG_STUDY_INSTANCE: Tag = Tag(0x0020, 0x000D);
const TAG_SERIES_INSTANCE: Tag = Tag(0x0020, 0x000E);
const TAG_STUDY_ID: Tag = Tag(0x0020, 0x0010);
const TAG_SERIES_NUMBER: Tag = Tag(0x0020, 0x0011);
const TAG_INSTANCE_NUMBER: Tag = Tag(0x0020, 0x0013);
const TAG_PATIENT_ORIENTATION: Tag = Tag(0x0020, 0x0020);
const TAG_SAMPLES_PER_PIXEL: Tag = Tag(0x0028, 0x0002);
const TAG_PHOTOMETRIC: Tag = Tag(0x0028, 0x0004);
const TAG_PLANAR_CONFIGURATION: Tag = Tag(0x0028, 0x0006);
const TAG_ROWS: Tag = Tag(0x0028, 0x0010);
const TAG_COLUMNS: Tag = Tag(0x0028, 0x0011);
const TAG_PIXEL_ASPECT_RATIO: Tag = Tag(0x0028, 0x0034);
const TAG_BITS_ALLOCATED: Tag = Tag(0x0028, 0x0100);
const TAG_BITS_STORED: Tag = Tag(0x0028, 0x0101);
const TAG_HIGH_BIT: Tag = Tag(0x0028, 0x0102);
const TAG_PIXEL_REPRESENTATION: Tag = Tag(0x0028, 0x0103);
const TAG_WINDOW_CENTER: Tag = Tag(0x0028, 0x1050);
const TAG_WINDOW_WIDTH: Tag = Tag(0x0028, 0x1051);
const TAG_FRAME_OF_REFERENCE: Tag = Tag(0x3006, 0x0024);
const TAG_RELATIONSHIP_TYPE: Tag = Tag(0x0040, 0xA010);
const TAG_VALUE_TYPE: Tag = Tag(0x0040, 0xA040);
const TAG_CONCEPT_NAME: Tag = Tag(0x0040, 0xA043);
const TAG_CONTINUITY: Tag = Tag(0x0040, 0xA050);
const TAG_PERSON_NAME: Tag = Tag(0x0040, 0xA123);
const TAG_UID: Tag = Tag(0x0040, 0xA124);
const TAG_TEXT_VALUE: Tag = Tag(0x0040, 0xA160);
const TAG_CONCEPT_CODE: Tag = Tag(0x0040, 0xA168);
const TAG_MEASURED_VALUE: Tag = Tag(0x0040, 0xA300);
const TAG_NUMERIC_VALUE: Tag = Tag(0x0040, 0xA30A);
const TAG_PREDECESSOR_DOCUMENTS: Tag = Tag(0x0040, 0xA360);
const TAG_PERFORMED_PROCEDURE: Tag = Tag(0x0040, 0xA372);
const TAG_EVIDENCE: Tag = Tag(0x0040, 0xA375);
const TAG_COMPLETION_FLAG: Tag = Tag(0x0040, 0xA491);
const TAG_VERIFICATION_FLAG: Tag = Tag(0x0040, 0xA493);
const TAG_CONTENT_TEMPLATE: Tag = Tag(0x0040, 0xA504);
const TAG_CONTENT_SEQUENCE: Tag = Tag(0x0040, 0xA730);
const TAG_TEMPLATE_IDENTIFIER: Tag = Tag(0x0040, 0xDB00);
const TAG_GRAPHIC_DATA: Tag = Tag(0x0070, 0x0022);
const TAG_GRAPHIC_TYPE: Tag = Tag(0x0070, 0x0023);
const TAG_UNITS: Tag = Tag(0x0040, 0x08EA);
const TAG_PIXEL_DATA: Tag = Tag(0x7FE0, 0x0010);

const ITEM_TAG: Tag = Tag(0xFFFE, 0xE000);
const ITEM_DELIMITER: Tag = Tag(0xFFFE, 0xE00D);
const SEQUENCE_DELIMITER: Tag = Tag(0xFFFE, 0xE0DD);

const RELATIONSHIPS: [&str; 5] = [
    "CONTAINS",
    "HAS_OBS_CONTEXT",
    "HAS_PROPERTIES",
    "INFERRED_FROM",
    "SELECTED_FROM",
];

const GRAPHIC_TYPES: [&str; 4] = ["POINT", "POLYLINE", "CIRCLE", "ELLIPSE"];

const SR_CLASSES: [&str; 3] = [
    "1.2.840.10008.5.1.4.1.1.88.22",
    "1.2.840.10008.5.1.4.1.1.88.33",
    SOP_TID1500,
];

// ---------------------------------------------------------------------------
// JSON surface
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Concept {
    pub scheme: String,
    pub value: String,
    pub meaning: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ContentItem {
    pub relationship: Option<String>,
    pub value_type: String,
    pub concept: Concept,
    #[serde(default)]
    pub children: Vec<ContentItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_meaning: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<Concept>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sop_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sop_instance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphic: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<Vec<f64>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_of_reference: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentReference {
    pub series: String,
    pub sop_class: String,
    pub sop_instance: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TidSource {
    pub study: String,
    pub series: String,
    pub sop_class: String,
    pub sop_instance: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportSource {
    pub study: String,
    pub patient_name: String,
    pub patient_id: String,
    pub study_date: String,
    pub study_time: String,
    pub accession: String,
    pub content_date: String,
    pub content_time: String,
    pub evidence: Vec<DocumentReference>,
    pub predecessors: Vec<DocumentReference>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TidGroups {
    pub study: String,
    pub series: String,
    pub sop_class: String,
    pub sop_instance: String,
    pub predecessors: Vec<String>,
    pub groups: Vec<ContentItem>,
    pub unread: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyObjectRequest {
    pub title: String,
    pub study: String,
    pub series: String,
    pub instance: String,
    pub referenced_class: String,
    pub referenced_instance: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyObjectDocument {
    pub title: String,
    pub referenced_class: String,
    pub referenced_instance: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyReference {
    pub sop_class: String,
    pub sop_instance: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<i64>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeyObjects {
    pub study: String,
    pub series: String,
    pub sop_instance: String,
    pub content_date: String,
    pub content_time: String,
    pub instance_number: f64,
    pub manufacturer: String,
    pub references: Vec<KeyReference>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecondaryCaptureRequest {
    pub study: String,
    pub series: String,
    pub instance: String,
    pub columns: i64,
    pub rows: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureSource {
    pub series: String,
    pub sop_class: String,
    pub instance: String,
    #[serde(default)]
    pub referenced_frame: Option<i64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StudyIdentity {
    pub patient_name: Option<String>,
    pub patient_id: Option<String>,
    pub patient_birth_date: Option<String>,
    pub patient_sex: Option<String>,
    pub study_date: Option<String>,
    pub study_time: Option<String>,
    pub referring_physician_name: Option<String>,
    pub study_id: Option<String>,
    pub accession: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderedSecondaryCapture {
    pub source_study: String,
    pub sources: Vec<CaptureSource>,
    pub series: String,
    pub instance: String,
    pub columns: i64,
    pub rows: i64,
    pub format: String,
    #[serde(default)]
    pub pixel_aspect_ratio: Option<Vec<i64>>,
    pub identity: StudyIdentity,
}

// ---------------------------------------------------------------------------
// Raw data model
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Value {
    Bytes(Vec<u8>),
    Sequence(Vec<Dataset>),
}

#[derive(Clone, Debug)]
struct Element {
    tag: Tag,
    vr: Option<VR>,
    value: Value,
}

type Dataset = Vec<Element>;

struct Parsed {
    dataset: Dataset,
    deflated: bool,
    little: bool,
    /// The file meta names Ocelli's fixed Implementation Class UID and the
    /// file is not deflated, so this is a file this package's writer
    /// produced. Its writer never deflates, so a deflated stream is not its
    /// own output whatever the meta says.
    ocelli_writer: bool,
}

// ---------------------------------------------------------------------------
// Parser over the preflighted bytes
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Budget {
    elements: usize,
    items: usize,
}

impl Budget {
    fn element(&mut self) -> Option<()> {
        self.elements = self.elements.checked_add(1)?;
        (self.elements <= DOCUMENT_ELEMENT_LIMIT).then_some(())
    }

    fn item(&mut self) -> Option<()> {
        self.items = self.items.checked_add(1)?;
        (self.items <= DOCUMENT_ITEM_LIMIT).then_some(())
    }
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
    little: bool,
    explicit: bool,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8], little: bool, explicit: bool) -> Self {
        Self {
            data,
            at: 0,
            little,
            explicit,
        }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.at)
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let slice = self.data.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    fn u16(&mut self) -> Option<u16> {
        let bytes: [u8; 2] = self.take(2)?.try_into().ok()?;
        Some(if self.little {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        })
    }

    fn u32(&mut self) -> Option<u32> {
        let bytes: [u8; 4] = self.take(4)?.try_into().ok()?;
        Some(if self.little {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        })
    }

    fn tag(&mut self) -> Option<Tag> {
        let group = self.u16()?;
        let element = self.u16()?;
        Some(Tag(group, element))
    }

    fn header(&mut self, tag: Tag) -> Option<(Option<VR>, u32)> {
        if self.explicit {
            let bytes: [u8; 2] = self.take(2)?.try_into().ok()?;
            let vr = VR::from_binary(bytes)?;
            if long_vr(vr) {
                let _reserved = self.take(2)?;
                let length = self.u32()?;
                Some((Some(vr), length))
            } else {
                let length = self.u16()?;
                Some((Some(vr), u32::from(length)))
            }
        } else {
            let length = self.u32()?;
            let vr = if length == u32::MAX || is_sq_tag(tag) {
                Some(VR::SQ)
            } else {
                vr_for_tag(tag)
            };
            Some((vr, length))
        }
    }

    fn dataset(&mut self, end: Option<usize>, budget: &mut Budget) -> Option<Dataset> {
        let mut elements = Vec::new();
        loop {
            if end.is_some_and(|end| self.at >= end) {
                return Some(elements);
            }
            if self.remaining() < 8 {
                if end.is_none() {
                    return Some(elements);
                }
                return None;
            }
            let tag = self.tag()?;
            if tag == ITEM_DELIMITER || tag == SEQUENCE_DELIMITER {
                let _length = self.u32()?;
                if end.is_some() {
                    return None;
                }
                return Some(elements);
            }
            if tag == ITEM_TAG {
                return None;
            }
            budget.element()?;
            elements.push(self.element(tag, budget)?);
        }
    }

    fn element(&mut self, tag: Tag, budget: &mut Budget) -> Option<Element> {
        let (vr, length) = self.header(tag)?;
        if length == u32::MAX {
            if vr != Some(VR::SQ) {
                return None;
            }
            let items = self.sequence_undefined(budget)?;
            return Some(Element {
                tag,
                vr: Some(VR::SQ),
                value: Value::Sequence(items),
            });
        }
        let size = usize::try_from(length).ok()?;
        if vr == Some(VR::SQ) || (vr.is_none() && is_sq_tag(tag)) {
            let end = self.at.checked_add(size)?;
            let items = self.sequence_defined(end, budget)?;
            return Some(Element {
                tag,
                vr: Some(VR::SQ),
                value: Value::Sequence(items),
            });
        }
        let bytes = self.take(size)?.to_vec();
        Some(Element {
            tag,
            vr,
            value: Value::Bytes(bytes),
        })
    }

    fn sequence_defined(&mut self, end: usize, budget: &mut Budget) -> Option<Vec<Dataset>> {
        let mut items = Vec::new();
        while self.at < end {
            let tag = self.tag()?;
            if tag != ITEM_TAG {
                return None;
            }
            let length = self.u32()?;
            budget.item()?;
            items.push(self.item(length, budget)?);
        }
        if self.at != end {
            return None;
        }
        Some(items)
    }

    fn sequence_undefined(&mut self, budget: &mut Budget) -> Option<Vec<Dataset>> {
        let mut items = Vec::new();
        loop {
            let tag = self.tag()?;
            if tag == SEQUENCE_DELIMITER {
                let _length = self.u32()?;
                return Some(items);
            }
            if tag != ITEM_TAG {
                return None;
            }
            let length = self.u32()?;
            budget.item()?;
            items.push(self.item(length, budget)?);
        }
    }

    fn item(&mut self, length: u32, budget: &mut Budget) -> Option<Dataset> {
        if length == u32::MAX {
            return self.dataset(None, budget);
        }
        let size = usize::try_from(length).ok()?;
        let end = self.at.checked_add(size)?;
        let dataset = self.dataset(Some(end), budget)?;
        if self.at != end {
            return None;
        }
        Some(dataset)
    }
}

fn long_vr(vr: VR) -> bool {
    matches!(
        vr,
        VR::OB
            | VR::OD
            | VR::OF
            | VR::OL
            | VR::OV
            | VR::OW
            | VR::SQ
            | VR::SV
            | VR::UC
            | VR::UN
            | VR::UR
            | VR::UT
            | VR::UV
    )
}

/// The sequence tags this reader walks in an implicit VR data set. Every tag
/// Ocelli reads or writes is here, and an undefined length is a sequence
/// whatever the tag, PS3.5 7.5.2.
fn is_sq_tag(tag: Tag) -> bool {
    matches!(
        tag,
        TAG_CONTENT_SEQUENCE
            | TAG_CONCEPT_NAME
            | TAG_CONCEPT_CODE
            | TAG_MEASURED_VALUE
            | TAG_UNITS
            | TAG_PREDECESSOR_DOCUMENTS
            | TAG_EVIDENCE
            | TAG_PERFORMED_PROCEDURE
            | TAG_CONTENT_TEMPLATE
            | TAG_CODING_SCHEME_IDENTIFICATION
            | TAG_REFERENCED_SERIES_SEQUENCE
            | TAG_REFERENCED_SOP_SEQUENCE
            | TAG_SOURCE_IMAGE_SEQUENCE
            | TAG_REFERENCED_PERFORMED_STEP
    )
}

/// The value representation of a primitive this reader decodes in an implicit
/// VR data set. An unknown tag stays bytes and is ignored.
fn vr_for_tag(tag: Tag) -> Option<VR> {
    match tag {
        TAG_SPECIFIC_CHARACTER_SET
        | TAG_MODALITY
        | TAG_VALUE_TYPE
        | TAG_CONTINUITY
        | TAG_RELATIONSHIP_TYPE
        | TAG_COMPLETION_FLAG
        | TAG_VERIFICATION_FLAG
        | TAG_PHOTOMETRIC
        | TAG_IMAGE_TYPE
        | TAG_CONVERSION_TYPE
        | TAG_PATIENT_SEX
        | TAG_MAPPING_RESOURCE
        | TAG_GRAPHIC_TYPE
        | TAG_PATIENT_ORIENTATION
        | TAG_TEMPLATE_IDENTIFIER => Some(VR::CS),
        TAG_SOP_CLASS
        | TAG_SOP_INSTANCE
        | TAG_STUDY_INSTANCE
        | TAG_SERIES_INSTANCE
        | TAG_REFERENCED_SOP_CLASS
        | TAG_REFERENCED_SOP_INSTANCE
        | TAG_UID
        | TAG_FRAME_OF_REFERENCE => Some(VR::UI),
        TAG_STUDY_DATE | TAG_CONTENT_DATE | TAG_PATIENT_BIRTH_DATE => Some(VR::DA),
        TAG_STUDY_TIME | TAG_CONTENT_TIME => Some(VR::TM),
        TAG_ACCESSION
        | TAG_STUDY_ID
        | TAG_CODE_VALUE
        | TAG_CODING_SCHEME
        | TAG_CODING_SCHEME_VERSION => Some(VR::SH),
        TAG_CODING_SCHEME_NAME | TAG_CODING_SCHEME_ORGANIZATION => Some(VR::ST),
        TAG_MANUFACTURER | TAG_CODE_MEANING | TAG_PATIENT_ID => Some(VR::LO),
        TAG_REFERRING_PHYSICIAN | TAG_PATIENT_NAME | TAG_PERSON_NAME => Some(VR::PN),
        TAG_SERIES_NUMBER
        | TAG_INSTANCE_NUMBER
        | TAG_REFERENCED_FRAME_NUMBER
        | TAG_PIXEL_ASPECT_RATIO => Some(VR::IS),
        TAG_SAMPLES_PER_PIXEL
        | TAG_PLANAR_CONFIGURATION
        | TAG_ROWS
        | TAG_COLUMNS
        | TAG_BITS_ALLOCATED
        | TAG_BITS_STORED
        | TAG_HIGH_BIT
        | TAG_PIXEL_REPRESENTATION => Some(VR::US),
        TAG_NUMERIC_VALUE | TAG_WINDOW_CENTER | TAG_WINDOW_WIDTH => Some(VR::DS),
        TAG_TEXT_VALUE => Some(VR::UT),
        TAG_GRAPHIC_DATA => Some(VR::FL),
        TAG_PIXEL_DATA => Some(VR::OB),
        _ => None,
    }
}

fn parse(bytes: &[u8]) -> Option<Parsed> {
    let adapted = adapt_document(bytes, DOCUMENT_DATASET_MAX).ok()?;
    let (little, explicit, deflated) = match adapted.dispatch {
        DispatchPath::ImplicitVrLittleEndian => (true, false, false),
        DispatchPath::ExplicitVrLittleEndian => (true, true, false),
        DispatchPath::ExplicitVrBigEndian => (false, true, false),
        DispatchPath::DeflatedExplicitVrLittleEndian => (true, true, true),
        DispatchPath::Encapsulated => return None,
    };
    // A deflated stream cannot be confirmed as this package's own output by
    // the meta alone, and the writer never deflates, so the legacy reading
    // stays with a file the writer itself could have produced. The meta group
    // PS3.10 Table 7.1-1 makes Type 1 (0002,0012) always readable, so the
    // adapted envelope already carries the value this check needs.
    let ocelli_writer =
        !deflated && adapted.meta.implementation_class_uid() == IMPLEMENTATION_CLASS;
    let mut reader = Reader::new(&adapted.bytes, little, explicit);
    let mut budget = Budget::default();
    let dataset = reader.dataset(None, &mut budget)?;
    Some(Parsed {
        dataset,
        deflated,
        little,
        ocelli_writer,
    })
}

fn find(dataset: &Dataset, tag: Tag) -> Option<&Element> {
    dataset.iter().find(|element| element.tag == tag)
}

fn bytes_of(element: &Element) -> Option<&[u8]> {
    match &element.value {
        Value::Bytes(bytes) => Some(bytes),
        Value::Sequence(_) => None,
    }
}

fn items_of(dataset: &Dataset, tag: Tag) -> &[Dataset] {
    match find(dataset, tag).map(|element| &element.value) {
        Some(Value::Sequence(items)) => items.as_slice(),
        _ => &[],
    }
}

fn string_value(dataset: &Dataset, tag: Tag) -> Option<String> {
    let raw = bytes_of(find(dataset, tag)?)?;
    Some(latin1_text(raw))
}

fn trim_padding(raw: &[u8]) -> &[u8] {
    let end = raw
        .iter()
        .rposition(|byte| *byte != 0 && *byte != b' ')
        .map_or(0, |at| at.saturating_add(1));
    raw.get(..end).unwrap_or(&[])
}

/// The bytes of a string as their code points, the decode dcmjs applies
/// inside a sequence item. Every byte has its own image, so the inverse is
/// exact.
fn latin1_text(raw: &[u8]) -> String {
    trim_padding(raw)
        .iter()
        .map(|byte| char::from(*byte))
        .collect()
}

// ---------------------------------------------------------------------------
// Character sets
// ---------------------------------------------------------------------------

#[derive(Clone)]
enum TextCodec {
    Ascii,
    Latin1,
    Turkish,
    Latin9,
    Utf8,
    DicomSingle(SpecificCharacterSet, bool),
    DicomMulti(SpecificCharacterSet),
    Unread,
}

enum CharsetState {
    Absent,
    Present(Vec<String>),
    Malformed,
}

fn charset_state(dataset: &Dataset) -> CharsetState {
    let Some(element) = find(dataset, TAG_SPECIFIC_CHARACTER_SET) else {
        return CharsetState::Absent;
    };
    let Some(raw) = bytes_of(element) else {
        return CharsetState::Malformed;
    };
    let text = latin1_text(raw);
    CharsetState::Present(
        text.split('\\')
            .map(|part| part.trim().to_owned())
            .collect(),
    )
}

fn codec_for(values: &[String]) -> TextCodec {
    if values.len() != 1 {
        return TextCodec::Unread;
    }
    let term = values.first().map_or("", String::as_str);
    match term {
        "" | "ISO_IR 6" => TextCodec::Ascii,
        "ISO_IR 100" => TextCodec::Latin1,
        "ISO_IR 148" => TextCodec::Turkish,
        "ISO_IR 203" => TextCodec::Latin9,
        "ISO_IR 192" => TextCodec::Utf8,
        "GB18030" => SpecificCharacterSet::from_code("GB18030")
            .map_or(TextCodec::Unread, TextCodec::DicomMulti),
        "GBK" => {
            SpecificCharacterSet::from_code("GBK").map_or(TextCodec::Unread, TextCodec::DicomMulti)
        }
        "ISO_IR 101" => single("ISO_IR 101"),
        "ISO_IR 109" => single("ISO_IR 109"),
        "ISO_IR 110" => single("ISO_IR 110"),
        "ISO_IR 126" => single("ISO_IR 126"),
        "ISO_IR 127" => single("ISO_IR 127"),
        "ISO_IR 138" => single("ISO_IR 138"),
        "ISO_IR 144" => single("ISO_IR 144"),
        "ISO_IR 166" => SpecificCharacterSet::from_code("ISO_IR 166")
            .map_or(TextCodec::Unread, |set| TextCodec::DicomSingle(set, true)),
        _ => TextCodec::Unread,
    }
}

fn single(term: &str) -> TextCodec {
    SpecificCharacterSet::from_code(term)
        .map_or(TextCodec::Unread, |set| TextCodec::DicomSingle(set, false))
}

fn text_codec(parsed: &Parsed) -> TextCodec {
    match charset_state(&parsed.dataset) {
        CharsetState::Absent => {
            if parsed.ocelli_writer {
                // A file this package wrote before the writer named its set
                // holds UTF-8, so the default repertoire is not the reading
                // even though PS3.3 C.12.1.1.2 says it is. Bytes that are not
                // valid UTF-8 stay unread rather than guessed.
                TextCodec::Utf8
            } else {
                TextCodec::Ascii
            }
        }
        CharsetState::Malformed => TextCodec::Unread,
        CharsetState::Present(values) => {
            if parsed.deflated {
                // A deflated data set cannot be walked for its set, so a named
                // set is not confirmed, PS3.5 A.5. The default repertoire is
                // the only set this reader will take.
                TextCodec::Unread
            } else {
                codec_for(&values)
            }
        }
    }
}

fn c1_refused(raw: &[u8]) -> bool {
    raw.iter().any(|byte| (0x80..=0x9f).contains(byte))
}

fn tis620_undefined(byte: u8) -> bool {
    (0xdb..=0xde).contains(&byte) || byte >= 0xfc
}

fn single_byte_text(raw: &[u8], turkish: bool, latin9: bool) -> Option<String> {
    if c1_refused(raw) {
        return None;
    }
    Some(
        raw.iter()
            .map(|byte| match (*byte, turkish, latin9) {
                (0xd0, true, _) => 'Ğ',
                (0xdd, true, _) => 'İ',
                (0xde, true, _) => 'Ş',
                (0xf0, true, _) => 'ğ',
                (0xfd, true, _) => 'ı',
                (0xfe, true, _) => 'ş',
                (0xa4, _, true) => '€',
                (0xa6, _, true) => 'Š',
                (0xa8, _, true) => 'š',
                (0xb4, _, true) => 'Ž',
                (0xb8, _, true) => 'ž',
                (0xbc, _, true) => 'Œ',
                (0xbd, _, true) => 'œ',
                (0xbe, _, true) => 'Ÿ',
                (other, _, _) => char::from(other),
            })
            .collect(),
    )
}

impl TextCodec {
    fn decode(&self, raw: &[u8]) -> Option<String> {
        let raw = trim_padding(raw);
        match self {
            Self::Ascii => {
                if raw.iter().any(|byte| *byte > 0x7f) {
                    return None;
                }
                std::str::from_utf8(raw).ok().map(str::to_owned)
            }
            Self::Latin1 => single_byte_text(raw, false, false),
            Self::Turkish => single_byte_text(raw, true, false),
            Self::Latin9 => single_byte_text(raw, false, true),
            Self::Utf8 => std::str::from_utf8(raw).ok().map(str::to_owned),
            Self::DicomSingle(set, thai) => {
                if c1_refused(raw) || (*thai && raw.iter().any(|byte| tis620_undefined(*byte))) {
                    return None;
                }
                set.decode(raw).ok()
            }
            Self::DicomMulti(set) => set.decode(raw).ok(),
            Self::Unread => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Decoding a content tree
// ---------------------------------------------------------------------------

fn concept_of(dataset: &Dataset, codec: &TextCodec) -> Option<Concept> {
    let item = items_of(dataset, TAG_CONCEPT_NAME).first()?;
    code_of(item, codec)
}

/// The three code attributes of one code-sequence item. The Concept Code
/// Sequence of a CODE value type, PS3.3 C.17.3, holds them directly, unlike
/// a Concept Name Code Sequence, whose item this helper is handed.
fn code_of(item: &Dataset, codec: &TextCodec) -> Option<Concept> {
    let scheme = codec.decode(bytes_of(find(item, TAG_CODING_SCHEME)?)?)?;
    let value = codec.decode(bytes_of(find(item, TAG_CODE_VALUE)?)?)?;
    let meaning = codec.decode(bytes_of(find(item, TAG_CODE_MEANING)?)?)?;
    if scheme.is_empty() || value.is_empty() || meaning.is_empty() {
        return None;
    }
    Some(Concept {
        scheme,
        value,
        meaning,
    })
}

/// The decode the F-097 reader applies to a concept and a unit.
///
/// dcmjs decodes an item in a sequence as latin1 whatever the file declares,
/// so an undeclared set keeps that byte-for-byte image. A declared ISO_IR 192
/// is UTF-8 for every string of the data set, sequence items included,
/// PS3.3 C.12.1.1.2, and a file this package wrote before it declared a set
/// holds UTF-8 with the latin1 image kept for bytes that are not valid UTF-8.
#[derive(Clone, Copy)]
enum SimpleCodec {
    Utf8,
    Latin1,
    Utf8ThenLatin1,
}

fn is_utf8_set(values: &[String]) -> bool {
    matches!(values, [set] if set.as_str() == "ISO_IR 192")
}

fn simple_codec(parsed: &Parsed) -> SimpleCodec {
    match charset_state(&parsed.dataset) {
        CharsetState::Present(values) if is_utf8_set(&values) => SimpleCodec::Utf8,
        CharsetState::Absent if parsed.ocelli_writer => SimpleCodec::Utf8ThenLatin1,
        _ => SimpleCodec::Latin1,
    }
}

fn simple_text(raw: &[u8], codec: SimpleCodec) -> Option<String> {
    match codec {
        SimpleCodec::Utf8 => TextCodec::Utf8.decode(raw),
        SimpleCodec::Latin1 => Some(latin1_text(raw)),
        SimpleCodec::Utf8ThenLatin1 => TextCodec::Utf8
            .decode(raw)
            .or_else(|| Some(latin1_text(raw))),
    }
}

fn simple_concept_of(dataset: &Dataset, codec: SimpleCodec) -> Option<Concept> {
    let item = items_of(dataset, TAG_CONCEPT_NAME).first()?;
    let scheme = simple_text(bytes_of(find(item, TAG_CODING_SCHEME)?)?, codec)?;
    let value = simple_text(bytes_of(find(item, TAG_CODE_VALUE)?)?, codec)?;
    let meaning = simple_text(bytes_of(find(item, TAG_CODE_MEANING)?)?, codec)?;
    if scheme.is_empty() || value.is_empty() || meaning.is_empty() {
        return None;
    }
    Some(Concept {
        scheme,
        value,
        meaning,
    })
}

fn ds_number(element: Option<&Element>) -> Option<f64> {
    let text = latin1_text(bytes_of(element?)?);
    let first = text.split('\\').next()?;
    let value = first.trim().parse::<f64>().ok()?;
    value.is_finite().then_some(value)
}

fn is_numbers(element: &Element) -> Option<Vec<i64>> {
    let text = latin1_text(bytes_of(element)?);
    let mut values = Vec::new();
    for part in text.split('\\') {
        let parsed = part.trim().parse::<i64>().ok()?;
        values.push(parsed);
    }
    Some(values)
}

fn us_value(element: &Element, little: bool) -> Option<u16> {
    let raw = bytes_of(element)?;
    let bytes: [u8; 2] = raw.get(0..2)?.try_into().ok()?;
    Some(if little {
        u16::from_le_bytes(bytes)
    } else {
        u16::from_be_bytes(bytes)
    })
}

fn graphic_values(element: &Element, little: bool) -> Option<Vec<f64>> {
    match element.vr {
        Some(VR::FD) => {
            let raw = bytes_of(element)?;
            if raw.len() % 8 != 0 {
                return None;
            }
            let mut values = Vec::with_capacity(raw.len() / 8);
            for chunk in raw.chunks_exact(8) {
                let bytes: [u8; 8] = chunk.try_into().ok()?;
                let value = if little {
                    f64::from_le_bytes(bytes)
                } else {
                    f64::from_be_bytes(bytes)
                };
                if !value.is_finite() {
                    return None;
                }
                values.push(value);
            }
            Some(values)
        }
        Some(VR::DS) => {
            let text = latin1_text(bytes_of(element)?);
            let mut values = Vec::new();
            for part in text.split('\\') {
                let parsed = part.trim().parse::<f64>().ok()?;
                if !parsed.is_finite() {
                    return None;
                }
                values.push(parsed);
            }
            Some(values)
        }
        _ => {
            let raw = bytes_of(element)?;
            if raw.len() % 4 != 0 {
                return None;
            }
            let mut values = Vec::with_capacity(raw.len() / 4);
            for chunk in raw.chunks_exact(4) {
                let bytes: [u8; 4] = chunk.try_into().ok()?;
                let value = if little {
                    f32::from_le_bytes(bytes)
                } else {
                    f32::from_be_bytes(bytes)
                };
                if !value.is_finite() {
                    return None;
                }
                values.push(f64::from(value));
            }
            Some(values)
        }
    }
}

fn pairs(values: &[f64], width: usize) -> Option<Vec<Vec<f64>>> {
    if values.is_empty() || !values.len().is_multiple_of(width) {
        return None;
    }
    let mut points = Vec::with_capacity(values.len() / width);
    for chunk in values.chunks_exact(width) {
        points.push(chunk.to_vec());
    }
    Some(points)
}

fn graphic_count(graphic: &str, count: usize) -> bool {
    match graphic {
        "POINT" => count == 1,
        "POLYLINE" => count >= 2,
        "ELLIPSE" => count == 4,
        "CIRCLE" => count == 2,
        _ => false,
    }
}

fn relationship_name(raw: &str) -> Option<String> {
    let name = raw.replace(' ', "_");
    RELATIONSHIPS.contains(&name.as_str()).then_some(name)
}

fn decode_item(
    dataset: &Dataset,
    root: bool,
    codec: &TextCodec,
    little: bool,
) -> Option<ContentItem> {
    let relationship = if root {
        None
    } else {
        let raw = latin1_text(bytes_of(find(dataset, TAG_RELATIONSHIP_TYPE)?)?);
        Some(relationship_name(&raw)?)
    };
    let concept = concept_of(dataset, codec)?;
    let mut children = Vec::new();
    for child in items_of(dataset, TAG_CONTENT_SEQUENCE) {
        children.push(decode_item(child, false, codec, little)?);
    }
    let value_type = latin1_text(bytes_of(find(dataset, TAG_VALUE_TYPE)?)?);
    let mut item = ContentItem {
        relationship,
        value_type: value_type.clone(),
        concept,
        children,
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
    };
    match value_type.as_str() {
        "CONTAINER" => {}
        "TEXT" => {
            item.text = Some(codec.decode(bytes_of(find(dataset, TAG_TEXT_VALUE)?)?)?);
        }
        "NUM" => {
            let measured = items_of(dataset, TAG_MEASURED_VALUE).first()?;
            let number = ds_number(find(measured, TAG_NUMERIC_VALUE))?;
            let units = items_of(measured, TAG_UNITS).first()?;
            let unit = codec.decode(bytes_of(find(units, TAG_CODE_VALUE)?)?)?;
            if unit.is_empty() {
                return None;
            }
            item.number = Some(number);
            item.unit = Some(unit.clone());
            // dcmjs omits a meaning it cannot read and one equal to the unit.
            item.unit_meaning = find(units, TAG_CODE_MEANING)
                .and_then(bytes_of)
                .and_then(|raw| codec.decode(raw))
                .filter(|meaning| !meaning.is_empty() && *meaning != unit);
            item.unit_version = find(units, TAG_CODING_SCHEME_VERSION)
                .and_then(bytes_of)
                .and_then(|raw| codec.decode(raw))
                .filter(|version| !version.is_empty());
        }
        "CODE" => {
            item.code = Some(code_of(
                items_of(dataset, TAG_CONCEPT_CODE).first()?,
                codec,
            )?);
        }
        "UIDREF" => {
            let uid = latin1_text(bytes_of(find(dataset, TAG_UID)?)?);
            if uid.is_empty() {
                return None;
            }
            item.uid = Some(uid);
        }
        "IMAGE" => {
            let references = items_of(dataset, TAG_REFERENCED_SOP_SEQUENCE);
            if references.len() != 1 {
                return None;
            }
            let reference = references.first()?;
            let sop_class = latin1_text(bytes_of(find(reference, TAG_REFERENCED_SOP_CLASS)?)?);
            let sop_instance =
                latin1_text(bytes_of(find(reference, TAG_REFERENCED_SOP_INSTANCE)?)?);
            if sop_class.is_empty() || sop_instance.is_empty() {
                return None;
            }
            item.sop_class = Some(sop_class);
            item.sop_instance = Some(sop_instance);
            if let Some(element) = find(reference, TAG_REFERENCED_FRAME_NUMBER) {
                let frames = is_numbers(element)?;
                if frames.len() != 1 {
                    return None;
                }
                let frame = *frames.first()?;
                if frame < 1 {
                    return None;
                }
                item.frame = Some(frame);
            }
        }
        "SCOORD" | "SCOORD3D" => {
            let graphic = latin1_text(bytes_of(find(dataset, TAG_GRAPHIC_TYPE)?)?);
            if !GRAPHIC_TYPES.contains(&graphic.as_str()) {
                return None;
            }
            let values = graphic_values(find(dataset, TAG_GRAPHIC_DATA)?, little)?;
            let width = if value_type == "SCOORD" { 2 } else { 3 };
            let points = pairs(&values, width)?;
            if !graphic_count(&graphic, points.len()) {
                return None;
            }
            if value_type == "SCOORD3D" {
                let frame = latin1_text(bytes_of(find(dataset, TAG_FRAME_OF_REFERENCE)?)?);
                if frame.is_empty() {
                    return None;
                }
                item.frame_of_reference = Some(frame);
            }
            item.graphic = Some(graphic);
            item.points = Some(points);
        }
        _ => return None,
    }
    Some(item)
}

fn num_item(dataset: &Dataset, codec: SimpleCodec) -> Option<ContentItem> {
    let value_type = string_value(dataset, TAG_VALUE_TYPE)?;
    if value_type != "NUM" {
        return None;
    }
    let concept = simple_concept_of(dataset, codec)?;
    let measured = items_of(dataset, TAG_MEASURED_VALUE).first()?;
    let number = ds_number(find(measured, TAG_NUMERIC_VALUE))?;
    let units = items_of(measured, TAG_UNITS).first()?;
    let unit = simple_text(bytes_of(find(units, TAG_CODE_VALUE)?)?, codec)?;
    if unit.is_empty() {
        return None;
    }
    Some(ContentItem {
        relationship: None,
        value_type: "NUM".to_owned(),
        concept,
        children: Vec::new(),
        text: None,
        number: Some(number),
        unit: Some(unit),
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
    })
}

fn collect_nums(dataset: &Dataset, found: &mut Vec<ContentItem>, codec: SimpleCodec) -> Option<()> {
    if string_value(dataset, TAG_VALUE_TYPE).as_deref() == Some("NUM") {
        found.push(num_item(dataset, codec)?);
    }
    for child in items_of(dataset, TAG_CONTENT_SEQUENCE) {
        collect_nums(child, found, codec)?;
    }
    Some(())
}

// ---------------------------------------------------------------------------
// Public readers
// ---------------------------------------------------------------------------

/// Read the legacy measurement-only projection of a TID 1500 report. Use
/// [`read_tid1500_groups`] to retain per-annotation context.
pub fn read_tid1500(bytes: &[u8]) -> Option<Vec<ContentItem>> {
    let parsed = parse(bytes)?;
    let codec = simple_codec(&parsed);
    let template = items_of(&parsed.dataset, TAG_CONTENT_TEMPLATE).first()?;
    if string_value(template, TAG_TEMPLATE_IDENTIFIER)?.as_str() != TEMPLATE_TID1500 {
        return None;
    }
    let mut groups: Option<&[Dataset]> = None;
    for item in items_of(&parsed.dataset, TAG_CONTENT_SEQUENCE) {
        let Some(concept) = items_of(item, TAG_CONCEPT_NAME).first() else {
            continue;
        };
        if string_value(concept, TAG_CODE_VALUE).as_deref() == Some(CODE_MEASUREMENTS) {
            groups = Some(items_of(item, TAG_CONTENT_SEQUENCE));
        }
    }
    let groups = groups?;
    let mut loaded = Vec::new();
    for group in groups {
        let mut found = Vec::new();
        collect_nums(group, &mut found, codec)?;
        if found.len() != 1 {
            return None;
        }
        loaded.push(found.into_iter().next()?);
    }
    if loaded.len() >= MEASUREMENT_ITEM_LIMIT {
        return None;
    }
    Some(loaded)
}

pub fn read_tid1500_groups(bytes: &[u8]) -> Option<TidGroups> {
    let parsed = parse(bytes)?;
    let codec = text_codec(&parsed);
    let template = items_of(&parsed.dataset, TAG_CONTENT_TEMPLATE).first()?;
    if string_value(template, TAG_TEMPLATE_IDENTIFIER)?.as_str() != TEMPLATE_TID1500 {
        return None;
    }
    let sop_class = string_value(&parsed.dataset, TAG_SOP_CLASS)?;
    if !SR_CLASSES.contains(&sop_class.as_str()) {
        return None;
    }
    let sop_instance = string_value(&parsed.dataset, TAG_SOP_INSTANCE)?;
    let study = string_value(&parsed.dataset, TAG_STUDY_INSTANCE)?;
    let series = string_value(&parsed.dataset, TAG_SERIES_INSTANCE)?;
    if sop_instance.is_empty() || study.is_empty() || series.is_empty() {
        return None;
    }
    let mut predecessors = Vec::new();
    for study_item in items_of(&parsed.dataset, TAG_PREDECESSOR_DOCUMENTS) {
        for series_item in items_of(study_item, TAG_REFERENCED_SERIES_SEQUENCE) {
            for instance in items_of(series_item, TAG_REFERENCED_SOP_SEQUENCE) {
                if let Some(uid) = string_value(instance, TAG_REFERENCED_SOP_INSTANCE)
                    .filter(|uid| !uid.is_empty())
                {
                    predecessors.push(uid);
                }
            }
        }
    }
    let mut groups = Vec::new();
    let mut unread = 0_usize;
    let mut found = false;
    for item in items_of(&parsed.dataset, TAG_CONTENT_SEQUENCE) {
        let Some(concept) = items_of(item, TAG_CONCEPT_NAME).first() else {
            continue;
        };
        if string_value(concept, TAG_CODE_VALUE).as_deref() != Some(CODE_MEASUREMENTS) {
            continue;
        }
        found = true;
        for group in items_of(item, TAG_CONTENT_SEQUENCE) {
            let decoded = match codec {
                TextCodec::Unread => None,
                _ => decode_item(group, true, &codec, parsed.little),
            };
            match decoded {
                Some(tree)
                    if tree.value_type == "CONTAINER" && tree.concept.value == CODE_GROUP =>
                {
                    groups.push(tree);
                }
                _ => unread = unread.saturating_add(1),
            }
        }
    }
    if !found || groups.len().saturating_add(unread) >= MEASUREMENT_ITEM_LIMIT {
        return None;
    }
    Some(TidGroups {
        study,
        series,
        sop_class,
        sop_instance,
        predecessors,
        groups,
        unread,
    })
}

pub fn read_key_object(bytes: &[u8]) -> Option<KeyObjectDocument> {
    let parsed = parse(bytes)?;
    let dataset = &parsed.dataset;
    let template = items_of(dataset, TAG_CONTENT_TEMPLATE).first()?;
    if string_value(template, TAG_TEMPLATE_IDENTIFIER)?.as_str() != TEMPLATE_TID2010 {
        return None;
    }
    if string_value(template, TAG_MAPPING_RESOURCE)?.as_str() != "DCMR" {
        return None;
    }
    if string_value(dataset, TAG_SOP_CLASS)?.as_str() != SOP_TID2010 {
        return None;
    }
    if string_value(dataset, TAG_MODALITY)?.as_str() != "KO" {
        return None;
    }
    if string_value(dataset, TAG_VALUE_TYPE)?.as_str() != "CONTAINER" {
        return None;
    }
    if string_value(dataset, TAG_CONTINUITY)?.as_str() != "SEPARATE" {
        return None;
    }
    if !code_is(dataset, CODE_KEY_TITLE) {
        return None;
    }
    let entries = items_of(dataset, TAG_CONTENT_SEQUENCE);
    if entries.len() != 2 {
        return None;
    }
    let mut title: Option<String> = None;
    let mut referenced_class: Option<String> = None;
    let mut referenced_instance: Option<String> = None;
    for item in entries {
        if string_value(item, TAG_RELATIONSHIP_TYPE)?.as_str() != "CONTAINS" {
            return None;
        }
        let value_type = string_value(item, TAG_VALUE_TYPE)?;
        if value_type == "TEXT" && code_is(item, CODE_KEY_DESCRIPTION) {
            if title.is_some() {
                return None;
            }
            let raw = bytes_of(find(item, TAG_TEXT_VALUE)?)?;
            let text = decode_key_title(raw)?;
            if text.is_empty() {
                return None;
            }
            title = Some(text);
        } else if ["IMAGE", "WAVEFORM", "COMPOSITE"].contains(&value_type.as_str()) {
            if referenced_class.is_some() {
                return None;
            }
            let reference = items_of(item, TAG_REFERENCED_SOP_SEQUENCE).first()?;
            let class = string_value(reference, TAG_REFERENCED_SOP_CLASS)?;
            let instance = string_value(reference, TAG_REFERENCED_SOP_INSTANCE)?;
            if class.is_empty() || instance.is_empty() {
                return None;
            }
            referenced_class = Some(class);
            referenced_instance = Some(instance);
        } else {
            return None;
        }
    }
    let referenced_class = referenced_class?;
    let referenced_instance = referenced_instance?;
    if !dicom_uid(&referenced_class) || !dicom_uid(&referenced_instance) {
        return None;
    }
    Some(KeyObjectDocument {
        title: title?,
        referenced_class,
        referenced_instance,
    })
}

/// dcmjs reads a UT as UTF-8 whatever the declared set says. Keep that
/// behaviour, with a latin1 fallback for a file another writer made.
fn decode_key_title(raw: &[u8]) -> Option<String> {
    TextCodec::Utf8
        .decode(raw)
        .or_else(|| TextCodec::Latin1.decode(raw))
}

fn code_is(dataset: &Dataset, code: &str) -> bool {
    let Some(concept) = items_of(dataset, TAG_CONCEPT_NAME).first() else {
        return false;
    };
    string_value(concept, TAG_CODE_VALUE).as_deref() == Some(code)
        && string_value(concept, TAG_CODING_SCHEME).as_deref() == Some("DCM")
}

fn reference_of(item: &Dataset) -> Option<KeyReference> {
    let references = items_of(item, TAG_REFERENCED_SOP_SEQUENCE);
    if references.len() != 1 {
        return None;
    }
    let reference = references.first()?;
    let sop_class = string_value(reference, TAG_REFERENCED_SOP_CLASS)?;
    let sop_instance = string_value(reference, TAG_REFERENCED_SOP_INSTANCE)?;
    if sop_class.is_empty() || sop_instance.is_empty() {
        return None;
    }
    if !dicom_uid(&sop_class) || !dicom_uid(&sop_instance) {
        return None;
    }
    let mut frame = None;
    if let Some(element) = find(reference, TAG_REFERENCED_FRAME_NUMBER) {
        let raw = bytes_of(element)?;
        if !trim_padding(raw).is_empty() {
            let frames = is_numbers(element)?;
            if frames.len() != 1 {
                return None;
            }
            let value = *frames.first()?;
            if value < 1 {
                return None;
            }
            frame = Some(value);
        }
    }
    Some(KeyReference {
        sop_class,
        sop_instance,
        frame,
    })
}

pub fn read_key_objects(bytes: &[u8]) -> Option<KeyObjects> {
    let parsed = parse(bytes)?;
    let dataset = &parsed.dataset;
    let template = items_of(dataset, TAG_CONTENT_TEMPLATE).first()?;
    if string_value(template, TAG_TEMPLATE_IDENTIFIER)?.as_str() != TEMPLATE_TID2010 {
        return None;
    }
    if string_value(template, TAG_MAPPING_RESOURCE)?.as_str() != "DCMR" {
        return None;
    }
    if string_value(dataset, TAG_SOP_CLASS)?.as_str() != SOP_TID2010 {
        return None;
    }
    let study = string_value(dataset, TAG_STUDY_INSTANCE)?;
    let series = string_value(dataset, TAG_SERIES_INSTANCE)?;
    let sop_instance = string_value(dataset, TAG_SOP_INSTANCE)?;
    if study.is_empty() || series.is_empty() || sop_instance.is_empty() {
        return None;
    }
    let mut references = Vec::new();
    for item in items_of(dataset, TAG_CONTENT_SEQUENCE) {
        let kind = string_value(item, TAG_VALUE_TYPE).unwrap_or_default();
        if !["IMAGE", "WAVEFORM", "COMPOSITE"].contains(&kind.as_str()) {
            continue;
        }
        references.push(reference_of(item)?);
    }
    if references.is_empty() {
        return None;
    }
    let instance_number = find(dataset, TAG_INSTANCE_NUMBER)
        .and_then(|element| ds_number(Some(element)))
        .filter(|value| value.is_finite())
        .unwrap_or(0.0);
    Some(KeyObjects {
        study,
        series,
        sop_instance,
        content_date: string_value(dataset, TAG_CONTENT_DATE).unwrap_or_default(),
        content_time: string_value(dataset, TAG_CONTENT_TIME).unwrap_or_default(),
        instance_number,
        manufacturer: string_value(dataset, TAG_MANUFACTURER).unwrap_or_default(),
        references,
    })
}

/// The packed raster of one Secondary Capture: columns, rows, pixels, each
/// four bytes little endian before the bytes.
pub fn read_secondary_capture(bytes: &[u8]) -> Option<Vec<u8>> {
    let parsed = parse(bytes)?;
    let dataset = &parsed.dataset;
    if string_value(dataset, TAG_SOP_CLASS)?.as_str() != SOP_SECONDARY_CAPTURE {
        return None;
    }
    if string_value(dataset, TAG_PHOTOMETRIC)?.as_str() != "MONOCHROME2" {
        return None;
    }
    if string_value(dataset, TAG_CONVERSION_TYPE)?.as_str() != "WSD" {
        return None;
    }
    if string_value(dataset, TAG_MODALITY)?.as_str() != "OT" {
        return None;
    }
    if us_value(find(dataset, TAG_SAMPLES_PER_PIXEL)?, parsed.little)? != 1
        || us_value(find(dataset, TAG_BITS_ALLOCATED)?, parsed.little)? != 8
        || us_value(find(dataset, TAG_BITS_STORED)?, parsed.little)? != 8
        || us_value(find(dataset, TAG_HIGH_BIT)?, parsed.little)? != 7
        || us_value(find(dataset, TAG_PIXEL_REPRESENTATION)?, parsed.little)? != 0
    {
        return None;
    }
    for tag in [
        TAG_WINDOW_CENTER,
        TAG_WINDOW_WIDTH,
        TAG_PATIENT_NAME,
        TAG_PATIENT_ID,
    ] {
        if find(dataset, tag).is_some() {
            return None;
        }
    }
    let columns = u32::from(us_value(find(dataset, TAG_COLUMNS)?, parsed.little)?);
    let rows = u32::from(us_value(find(dataset, TAG_ROWS)?, parsed.little)?);
    if columns < 1 || rows < 1 {
        return None;
    }
    let stored = bytes_of(find(dataset, TAG_PIXEL_DATA)?)?;
    let count = usize::try_from(columns)
        .ok()?
        .checked_mul(usize::try_from(rows).ok()?)?;
    let pixels = if stored.len() == count {
        stored
    } else {
        let pad = stored.get(count).copied();
        if count % 2 == 1 && stored.len() == count.saturating_add(1) && pad == Some(0) {
            stored.get(..count)?
        } else {
            return None;
        }
    };
    let mut packed = Vec::with_capacity(8_usize.saturating_add(pixels.len()));
    packed.extend_from_slice(&columns.to_le_bytes());
    packed.extend_from_slice(&rows.to_le_bytes());
    packed.extend_from_slice(pixels);
    Some(packed)
}

// ---------------------------------------------------------------------------
// UID and value validation
// ---------------------------------------------------------------------------

/// PS3.5 9.1: digits and single dots, at most 64 characters.
pub fn dicom_uid(value: &str) -> bool {
    if value.is_empty() || value.len() > 64 || value.starts_with('.') || value.ends_with('.') {
        return false;
    }
    for part in value.split('.') {
        if part.is_empty() || part.len() > 1 && part.starts_with('0') {
            return false;
        }
        if !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
    }
    true
}

fn synthetic_uid(value: &str) -> bool {
    value.starts_with("2.25.") && dicom_uid(value)
}

fn new_capture_uid(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("2.25.") else {
        return false;
    };
    if rest.is_empty() || rest.len() > 39 || (rest.len() > 1 && rest.starts_with('0')) {
        return false;
    }
    if !rest.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    rest.parse::<u128>().is_ok()
}

fn capture_uid(value: &str) -> bool {
    if !dicom_uid(value) {
        return false;
    }
    let parts: Vec<&str> = value.split('.').collect();
    if parts.len() < 3 {
        return false;
    }
    let root = parts.first().copied().unwrap_or("");
    let child = parts.get(1).copied().unwrap_or("");
    root == "2"
        || ((root == "0" || root == "1") && child.parse::<u32>().is_ok_and(|number| number <= 39))
}

/// The report source's DATE grammar, PS3.5 6.2: eight digits.
fn source_date_ok(value: &str) -> bool {
    value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit())
}

/// The report source's TIME grammar, PS3.5 6.2: two, four or six digits and
/// an optional one to six digit fraction after the seconds.
fn source_time_ok(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 2
        || !bytes
            .get(..2)
            .is_some_and(|part| part.iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    if bytes.len() == 2 {
        return true;
    }
    if bytes.len() < 4
        || !bytes
            .get(2..4)
            .is_some_and(|part| part.iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    if bytes.len() == 4 {
        return true;
    }
    if bytes.len() < 6
        || !bytes
            .get(4..6)
            .is_some_and(|part| part.iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    if bytes.len() == 6 {
        return true;
    }
    let Some(fraction) = bytes.get(7..) else {
        return false;
    };
    bytes.get(6) == Some(&b'.')
        && !fraction.is_empty()
        && fraction.len() <= 6
        && fraction.iter().all(u8::is_ascii_digit)
}

/// The identity's DA grammar with a calendar check, PS3.5 6.2.
pub(crate) fn date_ok(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    if value.len() != 8 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    let year: u32 = value
        .get(0..4)
        .and_then(|part| part.parse().ok())
        .unwrap_or(0);
    let month: u32 = value
        .get(4..6)
        .and_then(|part| part.parse().ok())
        .unwrap_or(0);
    let day: u32 = value
        .get(6..8)
        .and_then(|part| part.parse().ok())
        .unwrap_or(0);
    if year == 0 || !(1..=12).contains(&month) {
        return false;
    }
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// The identity's bounded TM grammar, PS3.5 6.2: hour 00 to 23, minute 00 to
/// 59, second 00 to 60 and an optional one to six digit fraction.
pub(crate) fn identity_time_ok(value: &str) -> bool {
    let (whole, fraction) = match value.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (value, None),
    };
    if whole.len() != 2 && whole.len() != 4 && whole.len() != 6 {
        return false;
    }
    if !whole.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    let hour: u32 = whole
        .get(0..2)
        .and_then(|part| part.parse().ok())
        .unwrap_or(99);
    if hour > 23 {
        return false;
    }
    if whole.len() >= 4 {
        let minute: u32 = whole
            .get(2..4)
            .and_then(|part| part.parse().ok())
            .unwrap_or(99);
        if minute > 59 {
            return false;
        }
    }
    if whole.len() == 6 {
        let second: u32 = whole
            .get(4..6)
            .and_then(|part| part.parse().ok())
            .unwrap_or(99);
        if second > 60 {
            return false;
        }
    }
    match fraction {
        None => true,
        Some(fraction) => {
            whole.len() == 6
                && !fraction.is_empty()
                && fraction.len() <= 6
                && fraction.bytes().all(|byte| byte.is_ascii_digit())
        }
    }
}

fn reference_ok(reference: &DocumentReference) -> bool {
    dicom_uid(&reference.series)
        && dicom_uid(&reference.sop_class)
        && dicom_uid(&reference.sop_instance)
}

fn source_ok(source: &ReportSource, evidence: bool) -> bool {
    dicom_uid(&source.study)
        && source_date_ok(&source.content_date)
        && source_time_ok(&source.content_time)
        && (source.study_date.is_empty() || source_date_ok(&source.study_date))
        && (source.study_time.is_empty() || source_time_ok(&source.study_time))
        && (!evidence || !source.evidence.is_empty())
        && source.evidence.iter().all(reference_ok)
        && source.predecessors.iter().all(reference_ok)
}

fn identity_text(value: &str, limit: usize) -> bool {
    value.chars().count() <= limit && !value.contains('\\') && !value.chars().any(char::is_control)
}

fn person_name(value: &str) -> bool {
    if value.encode_utf16().count() > 386 {
        return false;
    }
    let groups: Vec<&str> = value.split('=').collect();
    groups.len() <= 3
        && groups
            .iter()
            .all(|group| identity_text(group, 64) && group.split('^').count() <= 5)
}

// ---------------------------------------------------------------------------
// In-memory data-set helpers
// ---------------------------------------------------------------------------

type InMemElement = DataElement<InMemDicomObject>;

fn object(elements: Vec<InMemElement>) -> InMemDicomObject {
    InMemDicomObject::from_element_iter(elements)
}

pub(crate) fn text(tag: Tag, vr: VR, value: &str) -> InMemElement {
    DataElement::new(tag, vr, PrimitiveValue::from(value))
}

pub(crate) fn seq(tag: Tag, items: Vec<InMemDicomObject>) -> InMemElement {
    DataElement::new(
        tag,
        VR::SQ,
        DicomValue::new_sequence(items, Length::UNDEFINED),
    )
}

fn us(tag: Tag, value: u16) -> InMemElement {
    DataElement::new(tag, VR::US, PrimitiveValue::U16([value].as_ref().into()))
}

fn bytes(tag: Tag, vr: VR, value: Vec<u8>) -> InMemElement {
    DataElement::new(tag, vr, PrimitiveValue::U8(value.into()))
}

#[allow(clippy::cast_possible_truncation)]
fn narrow(value: f64) -> f32 {
    value as f32
}

fn fl(tag: Tag, values: &[f64]) -> InMemElement {
    let narrowed: Vec<f32> = values.iter().map(|value| narrow(*value)).collect();
    DataElement::new(tag, VR::FL, PrimitiveValue::F32(narrowed.into()))
}

fn code_sequence(tag: Tag, concept: &Concept) -> InMemElement {
    seq(
        tag,
        vec![object(vec![
            text(TAG_CODE_VALUE, VR::SH, &concept.value),
            text(TAG_CODING_SCHEME, VR::SH, &concept.scheme),
            text(TAG_CODE_MEANING, VR::LO, &concept.meaning),
        ])],
    )
}

fn dcm_concept(value: &str, meaning: &str) -> Concept {
    Concept {
        scheme: "DCM".to_owned(),
        value: value.to_owned(),
        meaning: meaning.to_owned(),
    }
}

fn coded_concept(scheme: &str, value: &str, meaning: &str) -> Concept {
    Concept {
        scheme: scheme.to_owned(),
        value: value.to_owned(),
        meaning: meaning.to_owned(),
    }
}

// ---------------------------------------------------------------------------
// Writing the Part 10 envelope
// ---------------------------------------------------------------------------

/// Write one Part 10 file through dicom-rs's file meta and data-set machinery.
///
/// The data set is Explicit VR Little Endian. Strings are encoded as UTF-8,
/// the same encoding dcmjs uses for the PN and UT values this package writes,
/// even when the data set carries no Specific Character Set element.
///
/// `object` is taken by value. `with_meta` consumes it, and every caller
/// builds the object for this call and drops it afterwards, so cloning it
/// would copy a whole raster for nothing.
///
/// The written file is refused when it would not fit the reader: the data
/// set stays within `DOCUMENT_DATASET_MAX` and the file within
/// `DOCUMENT_FILE_MAX`. A writer that returned bytes its own reader refuses
/// is the defect this check exists to prevent.
pub(crate) fn part10(
    object: InMemDicomObject,
    sop_class: &str,
    sop_instance: &str,
) -> Option<Vec<u8>> {
    let file = object
        .with_meta(
            FileMetaTableBuilder::new()
                .media_storage_sop_class_uid(sop_class)
                .media_storage_sop_instance_uid(sop_instance)
                .transfer_syntax(EXPLICIT_LITTLE)
                .implementation_class_uid(IMPLEMENTATION_CLASS)
                .implementation_version_name(IMPLEMENTATION_VERSION),
        )
        .ok()?;
    let transfer_syntax = TransferSyntaxRegistry.get(EXPLICIT_LITTLE)?;
    let mut out = vec![0_u8; 128];
    out.extend_from_slice(b"DICM");
    file.write_meta(&mut out).ok()?;
    let dataset_start = out.len();
    file.write_dataset_with_ts_cs(&mut out, transfer_syntax, SpecificCharacterSet::ISO_IR_192)
        .ok()?;
    let dataset_length = out.len().saturating_sub(dataset_start);
    if dataset_length > DOCUMENT_DATASET_MAX || out.len() > DOCUMENT_FILE_MAX {
        return None;
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// Content-tree validation
// ---------------------------------------------------------------------------

fn valid_concept(concept: &Concept) -> bool {
    !concept.scheme.is_empty() && !concept.value.is_empty() && !concept.meaning.is_empty()
}

fn valid_points(
    points: &[Vec<f64>],
    width: usize,
    graphic: &str,
    coordinate_is_valid: fn(f64) -> bool,
) -> bool {
    if points.is_empty() || !graphic_count(graphic, points.len()) {
        return false;
    }
    points
        .iter()
        .all(|point| point.len() == width && point.iter().copied().all(coordinate_is_valid))
}

fn finite_fl(value: f64) -> bool {
    narrow(value).is_finite()
}

fn valid_item(item: &ContentItem, root: bool) -> bool {
    valid_item_fields(item, root, finite_fl)
        && item.children.iter().all(|child| valid_item(child, false))
}

pub(crate) fn valid_item_fields(
    item: &ContentItem,
    root: bool,
    coordinate_is_valid: fn(f64) -> bool,
) -> bool {
    let relationship_ok = if root {
        item.relationship.is_none()
    } else {
        item.relationship
            .as_deref()
            .is_some_and(|name| RELATIONSHIPS.contains(&name))
    };
    if !relationship_ok || !valid_concept(&item.concept) {
        return false;
    }
    match item.value_type.as_str() {
        "CONTAINER" => true,
        "TEXT" => item.text.is_some(),
        "NUM" => {
            item.number.is_some_and(f64::is_finite)
                && item.unit.as_deref().is_some_and(|unit| !unit.is_empty())
                && item
                    .unit_meaning
                    .as_deref()
                    .is_none_or(|meaning| !meaning.is_empty())
                && item
                    .unit_version
                    .as_deref()
                    .is_none_or(|version| !version.is_empty())
        }
        "CODE" => item.code.as_ref().is_some_and(valid_concept),
        "UIDREF" => item.uid.as_deref().is_some_and(|uid| !uid.is_empty()),
        "IMAGE" => {
            item.sop_class
                .as_deref()
                .is_some_and(|value| !value.is_empty())
                && item
                    .sop_instance
                    .as_deref()
                    .is_some_and(|value| !value.is_empty())
                && item.frame.is_none_or(|frame| frame >= 1)
        }
        "SCOORD" => item.graphic.as_deref().is_some_and(|graphic| {
            item.points
                .as_deref()
                .is_some_and(|points| valid_points(points, 2, graphic, coordinate_is_valid))
        }),
        "SCOORD3D" => {
            item.frame_of_reference
                .as_deref()
                .is_some_and(|frame| !frame.is_empty())
                && item.graphic.as_deref().is_some_and(|graphic| {
                    item.points
                        .as_deref()
                        .is_some_and(|points| valid_points(points, 3, graphic, coordinate_is_valid))
                })
        }
        _ => false,
    }
}

fn count_nodes(item: &ContentItem) -> usize {
    1_usize.saturating_add(
        item.children
            .iter()
            .map(count_nodes)
            .fold(0_usize, usize::saturating_add),
    )
}

pub(crate) fn format_ds(value: f64) -> String {
    if !value.is_finite() {
        // `valid_item` refuses a non-finite NUM before this point. The
        // fallback keeps a malformed tree from writing an invalid DS.
        return "0".to_owned();
    }
    if value == 0.0 {
        // dcmjs writes `(-0).toString()` as "0", so match it.
        return "0".to_owned();
    }
    let plain = value.to_string();
    if plain.len() <= DS_MAX_CHARS {
        return plain;
    }
    let scientific = format!("{value:e}");
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return plain;
    };
    let (sign, mantissa) = mantissa
        .strip_prefix('-')
        .map_or(("", mantissa), |rest| ("-", rest));
    let (lead, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    // The sign, the leading digit, the decimal point, `E` and the exponent
    // are fixed. Truncating the fraction rather than rounding it keeps the
    // parsed value finite even at f64::MAX, where rounding up would parse to
    // infinity. Truncation also keeps the sign and the exponent.
    let fixed = sign.len() + 1 + 1 + 1 + exponent.len();
    let available = DS_MAX_CHARS.saturating_sub(fixed);
    let digits = fraction.get(..available).unwrap_or(fraction);
    if digits.is_empty() {
        format!("{sign}{lead}E{exponent}")
    } else {
        format!("{sign}{lead}.{digits}E{exponent}")
    }
}

fn encode_item(item: &ContentItem, relationship: Option<&str>) -> InMemDicomObject {
    let named = relationship
        .or(item.relationship.as_deref())
        .unwrap_or("CONTAINS")
        .replace('_', " ");
    let mut elements = vec![
        text(TAG_RELATIONSHIP_TYPE, VR::CS, &named),
        text(TAG_VALUE_TYPE, VR::CS, &item.value_type),
        code_sequence(TAG_CONCEPT_NAME, &item.concept),
    ];
    match item.value_type.as_str() {
        "CONTAINER" => {
            elements.push(text(TAG_CONTINUITY, VR::CS, "SEPARATE"));
        }
        "TEXT" => {
            elements.push(text(
                TAG_TEXT_VALUE,
                VR::UT,
                item.text.as_deref().unwrap_or(""),
            ));
        }
        "NUM" => {
            let unit = item.unit.as_deref().unwrap_or("");
            let meaning = item.unit_meaning.as_deref().unwrap_or(unit);
            let mut units = vec![
                text(TAG_CODE_VALUE, VR::SH, unit),
                text(TAG_CODING_SCHEME, VR::SH, crate::measurement_codes::UCUM),
                text(TAG_CODE_MEANING, VR::LO, meaning),
            ];
            if let Some(version) = item.unit_version.as_deref() {
                units.push(text(TAG_CODING_SCHEME_VERSION, VR::SH, version));
            }
            elements.push(seq(
                TAG_MEASURED_VALUE,
                vec![object(vec![
                    text(
                        TAG_NUMERIC_VALUE,
                        VR::DS,
                        &format_ds(item.number.unwrap_or(0.0)),
                    ),
                    seq(TAG_UNITS, vec![object(units)]),
                ])],
            ));
        }
        "CODE" => {
            if let Some(code) = &item.code {
                elements.push(code_sequence(TAG_CONCEPT_CODE, code));
            }
        }
        "UIDREF" => {
            elements.push(text(TAG_UID, VR::UI, item.uid.as_deref().unwrap_or("")));
        }
        "IMAGE" => {
            let mut reference = vec![
                text(
                    TAG_REFERENCED_SOP_CLASS,
                    VR::UI,
                    item.sop_class.as_deref().unwrap_or(""),
                ),
                text(
                    TAG_REFERENCED_SOP_INSTANCE,
                    VR::UI,
                    item.sop_instance.as_deref().unwrap_or(""),
                ),
            ];
            if let Some(frame) = item.frame {
                reference.push(text(
                    TAG_REFERENCED_FRAME_NUMBER,
                    VR::IS,
                    &frame.to_string(),
                ));
            }
            elements.push(seq(TAG_REFERENCED_SOP_SEQUENCE, vec![object(reference)]));
        }
        "SCOORD" | "SCOORD3D" => {
            elements.push(text(
                TAG_GRAPHIC_TYPE,
                VR::CS,
                item.graphic.as_deref().unwrap_or("POINT"),
            ));
            let values: Vec<f64> = item
                .points
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .flat_map(|point| point.iter().copied())
                .collect();
            elements.push(fl(TAG_GRAPHIC_DATA, &values));
            if item.value_type == "SCOORD3D" {
                elements.push(text(
                    TAG_FRAME_OF_REFERENCE,
                    VR::UI,
                    item.frame_of_reference.as_deref().unwrap_or(""),
                ));
            }
        }
        _ => {}
    }
    if !item.children.is_empty() {
        elements.push(seq(
            TAG_CONTENT_SEQUENCE,
            item.children
                .iter()
                .map(|child| encode_item(child, None))
                .collect(),
        ));
    }
    object(elements)
}

// ---------------------------------------------------------------------------
// Shared document modules
// ---------------------------------------------------------------------------

pub(crate) fn study_identity(identity: &StudyIdentity) -> Option<Vec<InMemElement>> {
    let patient_name = identity.patient_name.clone().unwrap_or_default();
    let patient_id = identity.patient_id.clone().unwrap_or_default();
    let patient_birth_date = identity.patient_birth_date.clone().unwrap_or_default();
    let patient_sex = identity.patient_sex.clone().unwrap_or_default();
    let study_date = identity.study_date.clone().unwrap_or_default();
    let study_time = identity.study_time.clone().unwrap_or_default();
    let referring_physician = identity
        .referring_physician_name
        .clone()
        .unwrap_or_default();
    let study_id = identity.study_id.clone().unwrap_or_default();
    let accession = identity.accession.clone().unwrap_or_default();
    if !person_name(&patient_name)
        || !identity_text(&patient_id, 64)
        || !date_ok(&patient_birth_date)
        || !["", "M", "F", "O"].contains(&patient_sex.as_str())
        || !date_ok(&study_date)
        || (!study_time.is_empty() && !identity_time_ok(&study_time))
        || !person_name(&referring_physician)
        || !identity_text(&study_id, 16)
        || !identity_text(&accession, 16)
    {
        return None;
    }
    Some(vec![
        text(TAG_SPECIFIC_CHARACTER_SET, VR::CS, "ISO_IR 192"),
        text(TAG_PATIENT_NAME, VR::PN, &patient_name),
        text(TAG_PATIENT_ID, VR::LO, &patient_id),
        text(TAG_PATIENT_BIRTH_DATE, VR::DA, &patient_birth_date),
        text(TAG_PATIENT_SEX, VR::CS, &patient_sex),
        text(TAG_STUDY_DATE, VR::DA, &study_date),
        text(TAG_STUDY_TIME, VR::TM, &study_time),
        text(TAG_REFERRING_PHYSICIAN, VR::PN, &referring_physician),
        text(TAG_STUDY_ID, VR::SH, &study_id),
        text(TAG_ACCESSION, VR::SH, &accession),
    ])
}

fn document_modules(
    source: &ReportSource,
    modality: &str,
    sop_class: &str,
    sop_instance: &str,
    series_instance: &str,
    evidence: bool,
) -> Option<Vec<InMemElement>> {
    if !source_ok(source, evidence) {
        return None;
    }
    Some(vec![
        text(TAG_SPECIFIC_CHARACTER_SET, VR::CS, "ISO_IR 192"),
        text(TAG_SOP_CLASS, VR::UI, sop_class),
        text(TAG_SOP_INSTANCE, VR::UI, sop_instance),
        text(TAG_PATIENT_NAME, VR::PN, &source.patient_name),
        text(TAG_PATIENT_ID, VR::LO, &source.patient_id),
        text(TAG_PATIENT_BIRTH_DATE, VR::DA, ""),
        text(TAG_PATIENT_SEX, VR::CS, ""),
        text(TAG_STUDY_INSTANCE, VR::UI, &source.study),
        text(TAG_STUDY_DATE, VR::DA, &source.study_date),
        text(TAG_STUDY_TIME, VR::TM, &source.study_time),
        text(TAG_REFERRING_PHYSICIAN, VR::PN, ""),
        text(TAG_STUDY_ID, VR::SH, ""),
        text(TAG_ACCESSION, VR::SH, &source.accession),
        text(TAG_MODALITY, VR::CS, modality),
        text(TAG_SERIES_INSTANCE, VR::UI, series_instance),
        text(TAG_SERIES_NUMBER, VR::IS, "1"),
        seq(TAG_REFERENCED_PERFORMED_STEP, Vec::new()),
        text(TAG_MANUFACTURER, VR::LO, MANUFACTURER),
        text(TAG_INSTANCE_NUMBER, VR::IS, "1"),
        text(TAG_CONTENT_DATE, VR::DA, &source.content_date),
        text(TAG_CONTENT_TIME, VR::TM, &source.content_time),
    ])
}

fn hierarchy(study: &str, references: &[DocumentReference]) -> Vec<InMemDicomObject> {
    let mut series_order: Vec<&str> = Vec::new();
    let mut by_series: Vec<(&str, Vec<&DocumentReference>)> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for reference in references {
        if seen.contains(&reference.sop_instance.as_str()) {
            continue;
        }
        seen.push(&reference.sop_instance);
        match by_series
            .iter_mut()
            .find(|entry| entry.0 == reference.series.as_str())
        {
            None => {
                series_order.push(&reference.series);
                by_series.push((&reference.series, vec![reference]));
            }
            Some(entry) => entry.1.push(reference),
        }
    }
    let mut series_items = Vec::with_capacity(series_order.len());
    for series in series_order {
        let Some(entry) = by_series.iter().find(|entry| entry.0 == series) else {
            continue;
        };
        let instances: Vec<InMemDicomObject> = entry
            .1
            .iter()
            .map(|reference| {
                object(vec![
                    text(TAG_REFERENCED_SOP_CLASS, VR::UI, &reference.sop_class),
                    text(TAG_REFERENCED_SOP_INSTANCE, VR::UI, &reference.sop_instance),
                ])
            })
            .collect();
        series_items.push(object(vec![
            text(TAG_SERIES_INSTANCE, VR::UI, series),
            seq(TAG_REFERENCED_SOP_SEQUENCE, instances),
        ]));
    }
    vec![object(vec![
        text(TAG_STUDY_INSTANCE, VR::UI, study),
        seq(TAG_REFERENCED_SERIES_SEQUENCE, series_items),
    ])]
}

fn observer_context() -> Vec<InMemDicomObject> {
    vec![
        object(vec![
            text(TAG_RELATIONSHIP_TYPE, VR::CS, "HAS OBS CONTEXT"),
            text(TAG_VALUE_TYPE, VR::CS, "CODE"),
            code_sequence(
                TAG_CONCEPT_NAME,
                &dcm_concept(CODE_DEVICE_TYPE, "Observer Type"),
            ),
            code_sequence(TAG_CONCEPT_CODE, &dcm_concept(CODE_DEVICE, "Device")),
        ]),
        object(vec![
            text(TAG_RELATIONSHIP_TYPE, VR::CS, "HAS OBS CONTEXT"),
            text(TAG_VALUE_TYPE, VR::CS, "UIDREF"),
            code_sequence(
                TAG_CONCEPT_NAME,
                &dcm_concept(CODE_DEVICE_UID, "Device Observer UID"),
            ),
            text(TAG_UID, VR::UI, DEVICE_OBSERVER),
        ]),
        object(vec![
            text(TAG_RELATIONSHIP_TYPE, VR::CS, "HAS OBS CONTEXT"),
            text(TAG_VALUE_TYPE, VR::CS, "TEXT"),
            code_sequence(
                TAG_CONCEPT_NAME,
                &dcm_concept(CODE_DEVICE_NAME, "Device Observer Name"),
            ),
            text(TAG_TEXT_VALUE, VR::UT, MANUFACTURER),
        ]),
    ]
}

fn content_template() -> InMemElement {
    seq(
        TAG_CONTENT_TEMPLATE,
        vec![object(vec![
            text(TAG_MAPPING_RESOURCE, VR::CS, "DCMR"),
            text(TAG_TEMPLATE_IDENTIFIER, VR::CS, TEMPLATE_TID1500),
        ])],
    )
}

/// The dcmjs TID 1501 measurement of one NUM: its attributes only, with the
/// unit code's meaning the unit itself and no coding scheme version.
fn measurement_num(num: &ContentItem) -> InMemDicomObject {
    let unit = num.unit.as_deref().unwrap_or("");
    object(vec![
        text(TAG_RELATIONSHIP_TYPE, VR::CS, "CONTAINS"),
        text(TAG_VALUE_TYPE, VR::CS, "NUM"),
        code_sequence(TAG_CONCEPT_NAME, &num.concept),
        seq(
            TAG_MEASURED_VALUE,
            vec![object(vec![
                text(
                    TAG_NUMERIC_VALUE,
                    VR::DS,
                    &format_ds(num.number.unwrap_or(0.0)),
                ),
                seq(
                    TAG_UNITS,
                    vec![object(vec![
                        text(TAG_CODE_VALUE, VR::SH, unit),
                        text(TAG_CODING_SCHEME, VR::SH, crate::measurement_codes::UCUM),
                        text(TAG_CODE_MEANING, VR::LO, unit),
                    ])],
                ),
            ])],
        ),
    ])
}

fn measurement_group(num: &ContentItem) -> InMemDicomObject {
    object(vec![
        text(TAG_RELATIONSHIP_TYPE, VR::CS, "CONTAINS"),
        text(TAG_VALUE_TYPE, VR::CS, "CONTAINER"),
        code_sequence(
            TAG_CONCEPT_NAME,
            &dcm_concept(CODE_GROUP, "Measurement Group"),
        ),
        text(TAG_CONTINUITY, VR::CS, "SEPARATE"),
        seq(TAG_CONTENT_SEQUENCE, vec![measurement_num(num)]),
    ])
}

fn collect_root(item: &ContentItem, nums: &mut Vec<ContentItem>, operator: &mut Option<String>) {
    if item.value_type == "NUM" {
        nums.push(item.clone());
    }
    if operator.is_none()
        && item.value_type == "TEXT"
        && item.concept.scheme == "OCELLI"
        && item.concept.value == "operator"
    {
        *operator = item.text.clone();
    }
    for child in &item.children {
        collect_root(child, nums, operator);
    }
}

fn language_item() -> InMemDicomObject {
    object(vec![
        text(TAG_RELATIONSHIP_TYPE, VR::CS, "HAS CONCEPT MOD"),
        text(TAG_VALUE_TYPE, VR::CS, "CODE"),
        code_sequence(
            TAG_CONCEPT_NAME,
            &dcm_concept(CODE_LANGUAGE, "Language of Content Item and Descendants"),
        ),
        code_sequence(TAG_CONCEPT_CODE, &coded_concept("RFC5646", "en", "English")),
        seq(
            TAG_CONTENT_SEQUENCE,
            vec![object(vec![
                text(TAG_RELATIONSHIP_TYPE, VR::CS, "HAS CONCEPT MOD"),
                text(TAG_VALUE_TYPE, VR::CS, "CODE"),
                code_sequence(
                    TAG_CONCEPT_NAME,
                    &dcm_concept(CODE_LANGUAGE_COUNTRY, "Country of Language"),
                ),
                code_sequence(
                    TAG_CONCEPT_CODE,
                    &coded_concept("ISO3166_1", "US", "United States"),
                ),
            ])],
        ),
    ])
}

fn person_observer(operator: Option<&str>) -> InMemDicomObject {
    let name = operator
        .filter(|name| !name.is_empty())
        .unwrap_or("unknown^unknown");
    object(vec![
        text(TAG_RELATIONSHIP_TYPE, VR::CS, "HAS OBS CONTEXT"),
        text(TAG_VALUE_TYPE, VR::CS, "PNAME"),
        code_sequence(
            TAG_CONCEPT_NAME,
            &dcm_concept(CODE_PERSON_OBSERVER, "Person Observer Name"),
        ),
        text(TAG_PERSON_NAME, VR::PN, name),
    ])
}

fn procedure_reported() -> InMemDicomObject {
    object(vec![
        text(TAG_RELATIONSHIP_TYPE, VR::CS, "HAS CONCEPT MOD"),
        text(TAG_VALUE_TYPE, VR::CS, "CODE"),
        code_sequence(
            TAG_CONCEPT_NAME,
            &dcm_concept(CODE_PROCEDURE, "Procedure reported"),
        ),
        code_sequence(
            TAG_CONCEPT_CODE,
            &coded_concept("SCT", "363679005", "Imaging procedure"),
        ),
    ])
}

fn image_library(source: &TidSource) -> InMemDicomObject {
    let image = object(vec![
        text(TAG_RELATIONSHIP_TYPE, VR::CS, "CONTAINS"),
        text(TAG_VALUE_TYPE, VR::CS, "IMAGE"),
        seq(
            TAG_REFERENCED_SOP_SEQUENCE,
            vec![object(vec![
                text(TAG_REFERENCED_SOP_CLASS, VR::UI, &source.sop_class),
                text(TAG_REFERENCED_SOP_INSTANCE, VR::UI, &source.sop_instance),
            ])],
        ),
    ]);
    object(vec![
        text(TAG_RELATIONSHIP_TYPE, VR::CS, "CONTAINS"),
        text(TAG_VALUE_TYPE, VR::CS, "CONTAINER"),
        code_sequence(
            TAG_CONCEPT_NAME,
            &dcm_concept(CODE_IMAGE_LIBRARY, "Image Library"),
        ),
        text(TAG_CONTINUITY, VR::CS, "SEPARATE"),
        seq(
            TAG_CONTENT_SEQUENCE,
            vec![object(vec![
                text(TAG_RELATIONSHIP_TYPE, VR::CS, "CONTAINS"),
                text(TAG_VALUE_TYPE, VR::CS, "CONTAINER"),
                code_sequence(
                    TAG_CONCEPT_NAME,
                    &dcm_concept(CODE_IMAGE_LIBRARY_GROUP, "Image Library Group"),
                ),
                text(TAG_CONTINUITY, VR::CS, "SEPARATE"),
                seq(TAG_CONTENT_SEQUENCE, vec![image]),
            ])],
        ),
    ])
}

fn coding_scheme_identification() -> InMemElement {
    seq(
        TAG_CODING_SCHEME_IDENTIFICATION,
        vec![object(vec![
            text(TAG_CODING_SCHEME, VR::SH, "99dcmjs"),
            text(TAG_CODING_SCHEME_NAME, VR::ST, "Codes used for dcmjs"),
            text(TAG_CODING_SCHEME_VERSION, VR::SH, "0"),
            text(
                TAG_CODING_SCHEME_ORGANIZATION,
                VR::ST,
                "https://github.com/dcmjs-org/dcmjs",
            ),
        ])],
    )
}

fn instance_evidence(source: &TidSource) -> Vec<InMemDicomObject> {
    vec![object(vec![
        text(TAG_STUDY_INSTANCE, VR::UI, &source.study),
        seq(
            TAG_REFERENCED_SERIES_SEQUENCE,
            vec![object(vec![
                text(TAG_SERIES_INSTANCE, VR::UI, &source.series),
                seq(
                    TAG_REFERENCED_SOP_SEQUENCE,
                    vec![object(vec![
                        text(TAG_REFERENCED_SOP_CLASS, VR::UI, &source.sop_class),
                        text(TAG_REFERENCED_SOP_INSTANCE, VR::UI, &source.sop_instance),
                    ])],
                ),
            ])],
        ),
    ])]
}

// ---------------------------------------------------------------------------
// Writers
// ---------------------------------------------------------------------------

/// Whether any string the basic writer puts in the file is outside the
/// default repertoire, PS3.3 C.12.1.1.2.
///
/// The basic writer names ISO_IR 192 only when it has to. ASCII output keeps
/// the shape every file written before F-330 has, which is the compatibility
/// the legacy acceptance lane checks.
fn basic_needs_utf8(nums: &[ContentItem], operator: Option<&str>) -> bool {
    operator.is_some_and(|name| !name.is_ascii())
        || nums.iter().any(|num| {
            !num.concept.scheme.is_ascii()
                || !num.concept.value.is_ascii()
                || !num.concept.meaning.is_ascii()
                || num.unit.as_deref().is_some_and(|unit| !unit.is_ascii())
        })
}

/// Write the legacy one-measurement-per-group projection. Use
/// [`write_tid1500_groups`] to persist per-annotation context.
pub fn write_tid1500(
    items: &[ContentItem],
    source: &TidSource,
    series_instance: &str,
    sop_instance: &str,
) -> Option<Vec<u8>> {
    if source.study.is_empty()
        || source.series.is_empty()
        || source.sop_class.is_empty()
        || source.sop_instance.is_empty()
    {
        return None;
    }
    let mut count = 0_usize;
    let mut nums = Vec::new();
    let mut operator = None;
    for item in items {
        if !valid_item(item, true) {
            return None;
        }
        count = count.saturating_add(count_nodes(item));
        if count >= MEASUREMENT_ITEM_LIMIT {
            return None;
        }
        let mut found = Vec::new();
        collect_root(item, &mut found, &mut operator);
        if found.len() != 1 {
            return None;
        }
        nums.push(found.into_iter().next()?);
    }
    let mut content = vec![
        language_item(),
        person_observer(operator.as_deref()),
        procedure_reported(),
        image_library(source),
    ];
    content.push(object(vec![
        text(TAG_RELATIONSHIP_TYPE, VR::CS, "CONTAINS"),
        text(TAG_VALUE_TYPE, VR::CS, "CONTAINER"),
        code_sequence(
            TAG_CONCEPT_NAME,
            &dcm_concept(CODE_MEASUREMENTS, "Imaging Measurements"),
        ),
        text(TAG_CONTINUITY, VR::CS, "SEPARATE"),
        seq(
            TAG_CONTENT_SEQUENCE,
            nums.iter().map(measurement_group).collect(),
        ),
    ]));
    let mut dataset = vec![
        text(TAG_SOP_CLASS, VR::UI, SOP_TID1500),
        text(TAG_SOP_INSTANCE, VR::UI, sop_instance),
        text(TAG_STUDY_INSTANCE, VR::UI, &source.study),
        text(TAG_SERIES_INSTANCE, VR::UI, series_instance),
        text(TAG_MODALITY, VR::CS, "SR"),
        text(TAG_INSTANCE_NUMBER, VR::IS, "1"),
        text(TAG_COMPLETION_FLAG, VR::CS, "COMPLETE"),
        text(TAG_VERIFICATION_FLAG, VR::CS, "UNVERIFIED"),
        seq(TAG_REFERENCED_PERFORMED_STEP, Vec::new()),
        seq(TAG_PERFORMED_PROCEDURE, Vec::new()),
        seq(TAG_EVIDENCE, instance_evidence(source)),
        coding_scheme_identification(),
        content_template(),
        text(TAG_VALUE_TYPE, VR::CS, "CONTAINER"),
        code_sequence(
            TAG_CONCEPT_NAME,
            &dcm_concept(CODE_REPORT_TITLE, "Imaging Measurement Report"),
        ),
        text(TAG_CONTINUITY, VR::CS, "SEPARATE"),
        seq(TAG_CONTENT_SEQUENCE, content),
    ];
    if basic_needs_utf8(&nums, operator.as_deref()) {
        dataset.insert(0, text(TAG_SPECIFIC_CHARACTER_SET, VR::CS, "ISO_IR 192"));
    }
    let dataset = object(dataset);
    part10(dataset, SOP_TID1500, sop_instance)
}

pub fn write_tid1500_groups(
    groups: &[ContentItem],
    source: &ReportSource,
    series_instance: &str,
    sop_instance: &str,
) -> Option<Vec<u8>> {
    let empty = groups.is_empty();
    if empty && source.predecessors.is_empty() {
        return None;
    }
    let mut count = 0_usize;
    for group in groups {
        if !valid_item(group, true) {
            return None;
        }
        if group.value_type != "CONTAINER"
            || group.concept.value != CODE_GROUP
            || group.concept.scheme != "DCM"
        {
            return None;
        }
        count = count.saturating_add(count_nodes(group));
        if count >= MEASUREMENT_ITEM_LIMIT {
            return None;
        }
    }
    let mut dataset = document_modules(
        source,
        "SR",
        SOP_TID1500,
        sop_instance,
        series_instance,
        !empty,
    )?;
    let mut content = observer_context();
    content.push(object(vec![
        text(TAG_RELATIONSHIP_TYPE, VR::CS, "CONTAINS"),
        text(TAG_VALUE_TYPE, VR::CS, "CONTAINER"),
        code_sequence(
            TAG_CONCEPT_NAME,
            &dcm_concept(CODE_MEASUREMENTS, "Imaging Measurements"),
        ),
        text(TAG_CONTINUITY, VR::CS, "SEPARATE"),
        seq(
            TAG_CONTENT_SEQUENCE,
            groups
                .iter()
                .map(|group| encode_item(group, Some("CONTAINS")))
                .collect(),
        ),
    ]));
    dataset.extend([
        text(TAG_COMPLETION_FLAG, VR::CS, "COMPLETE"),
        text(TAG_VERIFICATION_FLAG, VR::CS, "UNVERIFIED"),
        seq(TAG_PERFORMED_PROCEDURE, Vec::new()),
        text(TAG_VALUE_TYPE, VR::CS, "CONTAINER"),
        code_sequence(
            TAG_CONCEPT_NAME,
            &dcm_concept(CODE_REPORT_TITLE, "Imaging Measurement Report"),
        ),
        text(TAG_CONTINUITY, VR::CS, "SEPARATE"),
        content_template(),
        seq(TAG_CONTENT_SEQUENCE, content),
    ]);
    if !source.evidence.is_empty() {
        dataset.push(seq(
            TAG_EVIDENCE,
            hierarchy(&source.study, &source.evidence),
        ));
    }
    if !source.predecessors.is_empty() {
        dataset.push(seq(
            TAG_PREDECESSOR_DOCUMENTS,
            hierarchy(&source.study, &source.predecessors),
        ));
    }
    let object = object(dataset);
    part10(object, SOP_TID1500, sop_instance)
}

fn item_type(sop_class: &str) -> &'static str {
    if IMAGE_CLASSES.contains(&sop_class) {
        "IMAGE"
    } else if WAVEFORM_CLASSES.contains(&sop_class) {
        "WAVEFORM"
    } else {
        "COMPOSITE"
    }
}

pub fn write_key_object(request: &KeyObjectRequest) -> Option<Vec<u8>> {
    if request.title.trim().is_empty() {
        return None;
    }
    if !synthetic_uid(&request.study)
        || !synthetic_uid(&request.series)
        || !synthetic_uid(&request.instance)
        || !dicom_uid(&request.referenced_class)
        || !dicom_uid(&request.referenced_instance)
    {
        return None;
    }
    let dataset = object(vec![
        text(TAG_SOP_CLASS, VR::UI, SOP_TID2010),
        text(TAG_SOP_INSTANCE, VR::UI, &request.instance),
        text(TAG_STUDY_INSTANCE, VR::UI, &request.study),
        text(TAG_SERIES_INSTANCE, VR::UI, &request.series),
        text(TAG_MODALITY, VR::CS, "KO"),
        text(TAG_VALUE_TYPE, VR::CS, "CONTAINER"),
        text(TAG_CONTINUITY, VR::CS, "SEPARATE"),
        code_sequence(
            TAG_CONCEPT_NAME,
            &dcm_concept(CODE_KEY_TITLE, "Of Interest"),
        ),
        seq(
            TAG_CONTENT_TEMPLATE,
            vec![object(vec![
                text(TAG_MAPPING_RESOURCE, VR::CS, "DCMR"),
                text(TAG_TEMPLATE_IDENTIFIER, VR::CS, TEMPLATE_TID2010),
            ])],
        ),
        seq(
            TAG_CONTENT_SEQUENCE,
            vec![
                object(vec![
                    text(TAG_RELATIONSHIP_TYPE, VR::CS, "CONTAINS"),
                    text(TAG_VALUE_TYPE, VR::CS, "TEXT"),
                    code_sequence(
                        TAG_CONCEPT_NAME,
                        &dcm_concept(CODE_KEY_DESCRIPTION, "Key Object Description"),
                    ),
                    text(TAG_TEXT_VALUE, VR::UT, &request.title),
                ]),
                object(vec![
                    text(TAG_RELATIONSHIP_TYPE, VR::CS, "CONTAINS"),
                    text(TAG_VALUE_TYPE, VR::CS, item_type(&request.referenced_class)),
                    seq(
                        TAG_REFERENCED_SOP_SEQUENCE,
                        vec![object(vec![
                            text(TAG_REFERENCED_SOP_CLASS, VR::UI, &request.referenced_class),
                            text(
                                TAG_REFERENCED_SOP_INSTANCE,
                                VR::UI,
                                &request.referenced_instance,
                            ),
                        ])],
                    ),
                ]),
            ],
        ),
    ]);
    part10(dataset, SOP_TID2010, &request.instance)
}

pub fn write_key_objects(
    references: &[KeyReference],
    source: &ReportSource,
    series_instance: &str,
    sop_instance: &str,
) -> Option<Vec<u8>> {
    if references.is_empty() {
        return None;
    }
    let mut evidence = Vec::new();
    for reference in references {
        let known = source
            .evidence
            .iter()
            .find(|known| known.sop_instance == reference.sop_instance)?;
        if !dicom_uid(&reference.sop_class) || reference.frame.is_some_and(|frame| frame < 1) {
            return None;
        }
        evidence.push(known.clone());
    }
    let mut dataset = document_modules(
        source,
        "KO",
        SOP_TID2010,
        sop_instance,
        series_instance,
        true,
    )?;
    let content: Vec<InMemDicomObject> = references
        .iter()
        .map(|reference| {
            let mut sop = vec![
                text(TAG_REFERENCED_SOP_CLASS, VR::UI, &reference.sop_class),
                text(TAG_REFERENCED_SOP_INSTANCE, VR::UI, &reference.sop_instance),
            ];
            if let Some(frame) = reference.frame {
                sop.push(text(
                    TAG_REFERENCED_FRAME_NUMBER,
                    VR::IS,
                    &frame.to_string(),
                ));
            }
            object(vec![
                text(TAG_RELATIONSHIP_TYPE, VR::CS, "CONTAINS"),
                text(TAG_VALUE_TYPE, VR::CS, item_type(&reference.sop_class)),
                seq(TAG_REFERENCED_SOP_SEQUENCE, vec![object(sop)]),
            ])
        })
        .collect();
    dataset.extend([
        seq(TAG_EVIDENCE, hierarchy(&source.study, &evidence)),
        text(TAG_VALUE_TYPE, VR::CS, "CONTAINER"),
        text(TAG_CONTINUITY, VR::CS, "SEPARATE"),
        code_sequence(
            TAG_CONCEPT_NAME,
            &dcm_concept(CODE_KEY_TITLE, "Of Interest"),
        ),
        seq(
            TAG_CONTENT_TEMPLATE,
            vec![object(vec![
                text(TAG_MAPPING_RESOURCE, VR::CS, "DCMR"),
                text(TAG_TEMPLATE_IDENTIFIER, VR::CS, TEMPLATE_TID2010),
            ])],
        ),
        seq(TAG_CONTENT_SEQUENCE, content),
    ]);
    let object = object(dataset);
    part10(object, SOP_TID2010, sop_instance)
}

pub fn write_secondary_capture(
    request: &SecondaryCaptureRequest,
    pixels: &[u8],
) -> Option<Vec<u8>> {
    if !synthetic_uid(&request.study)
        || !synthetic_uid(&request.series)
        || !synthetic_uid(&request.instance)
    {
        return None;
    }
    let columns = u16::try_from(request.columns).ok()?;
    let rows = u16::try_from(request.rows).ok()?;
    if columns < 1 || rows < 1 {
        return None;
    }
    let count = usize::from(columns).checked_mul(usize::from(rows))?;
    if pixels.len() != count {
        return None;
    }
    // The basic capture has no `MAX_CAPTURE_PIXELS`, but it still has a
    // raster ceiling. `DOCUMENT_BASIC_PIXELS_MAX` keeps the data set inside
    // `DOCUMENT_DATASET_MAX` once the image-module elements are added.
    if pixels.len() > DOCUMENT_BASIC_PIXELS_MAX {
        return None;
    }
    let dataset = object(vec![
        text(TAG_SOP_CLASS, VR::UI, SOP_SECONDARY_CAPTURE),
        text(TAG_SOP_INSTANCE, VR::UI, &request.instance),
        text(TAG_STUDY_INSTANCE, VR::UI, &request.study),
        text(TAG_SERIES_INSTANCE, VR::UI, &request.series),
        text(TAG_MODALITY, VR::CS, "OT"),
        text(TAG_CONVERSION_TYPE, VR::CS, "WSD"),
        text(TAG_INSTANCE_NUMBER, VR::IS, "1"),
        us(TAG_SAMPLES_PER_PIXEL, 1),
        text(TAG_PHOTOMETRIC, VR::CS, "MONOCHROME2"),
        us(TAG_ROWS, rows),
        us(TAG_COLUMNS, columns),
        us(TAG_BITS_ALLOCATED, 8),
        us(TAG_BITS_STORED, 8),
        us(TAG_HIGH_BIT, 7),
        us(TAG_PIXEL_REPRESENTATION, 0),
        bytes(TAG_PIXEL_DATA, VR::OB, pixels.to_vec()),
    ]);
    part10(dataset, SOP_SECONDARY_CAPTURE, &request.instance)
}

struct SourceInstance<'a> {
    instance: &'a str,
    series: &'a str,
    sop_class: &'a str,
    frames: Option<Vec<i64>>,
    bytes: usize,
}

fn source_images(capture: &RenderedSecondaryCapture) -> Option<Vec<InMemDicomObject>> {
    if capture.sources.is_empty() || capture.sources.len() > MAX_SOURCE_REFERENCES {
        return None;
    }
    let mut order: Vec<&str> = Vec::new();
    let mut by_instance: Vec<SourceInstance<'_>> = Vec::new();
    for source in &capture.sources {
        if !capture_uid(&source.series)
            || !capture_uid(&source.sop_class)
            || !capture_uid(&source.instance)
            || source.series == capture.series
            || source.series == capture.instance
            || source.instance == capture.series
            || source.instance == capture.instance
        {
            return None;
        }
        if source
            .referenced_frame
            .is_some_and(|frame| !(1..=MAX_IS).contains(&frame))
        {
            return None;
        }
        match by_instance
            .iter_mut()
            .find(|entry| entry.instance == source.instance)
        {
            None => {
                order.push(&source.instance);
                let frames = source.referenced_frame.map(|frame| vec![frame]);
                let bytes = source
                    .referenced_frame
                    .map_or(0, |frame| frame.to_string().len());
                by_instance.push(SourceInstance {
                    instance: &source.instance,
                    series: &source.series,
                    sop_class: &source.sop_class,
                    frames,
                    bytes,
                });
            }
            Some(entry) => {
                if entry.series != source.series || entry.sop_class != source.sop_class {
                    return None;
                }
                let frame = source.referenced_frame?;
                let frames = entry.frames.as_mut()?;
                if frames.contains(&frame) {
                    return None;
                }
                entry.bytes = entry
                    .bytes
                    .saturating_add(1)
                    .saturating_add(frame.to_string().len());
                if entry.bytes > MAX_SHORT_VR_BYTES {
                    return None;
                }
                frames.push(frame);
            }
        }
    }
    let mut items = Vec::with_capacity(order.len());
    for instance in order {
        let entry = by_instance
            .iter()
            .find(|entry| entry.instance == instance)?;
        let mut item = vec![
            text(TAG_REFERENCED_SOP_CLASS, VR::UI, entry.sop_class),
            text(TAG_REFERENCED_SOP_INSTANCE, VR::UI, entry.instance),
        ];
        if let Some(frames) = &entry.frames {
            let joined = frames
                .iter()
                .map(i64::to_string)
                .collect::<Vec<String>>()
                .join("\\");
            item.push(text(TAG_REFERENCED_FRAME_NUMBER, VR::IS, &joined));
        }
        items.push(object(item));
    }
    Some(items)
}

pub fn write_rendered_secondary_capture(
    capture: &RenderedSecondaryCapture,
    pixels: &[u8],
) -> Option<Vec<u8>> {
    let aspect = match &capture.pixel_aspect_ratio {
        None => None,
        Some(pair) => {
            if pair.len() != 2 {
                return None;
            }
            let first = *pair.first()?;
            let second = *pair.get(1)?;
            if !(1..=MAX_IS).contains(&first) || !(1..=MAX_IS).contains(&second) {
                return None;
            }
            (first != second).then_some([first, second])
        }
    };
    let columns = u16::try_from(capture.columns).ok()?;
    let rows = u16::try_from(capture.rows).ok()?;
    if columns < 1 || rows < 1 {
        return None;
    }
    let samples = if capture.format == "RGB" { 3_usize } else { 1 };
    if !capture_uid(&capture.source_study)
        || !new_capture_uid(&capture.series)
        || !new_capture_uid(&capture.instance)
        || capture.series == capture.instance
        || capture.series == capture.source_study
        || capture.instance == capture.source_study
        || (capture.format != "MONOCHROME2" && capture.format != "RGB")
    {
        return None;
    }
    let count = usize::from(columns).checked_mul(usize::from(rows))?;
    if count > MAX_CAPTURE_PIXELS || pixels.len() != count.checked_mul(samples)? {
        return None;
    }
    let mut dataset = study_identity(&capture.identity)?;
    let sources = source_images(capture)?;
    dataset.extend([
        text(TAG_SOP_CLASS, VR::UI, SOP_SECONDARY_CAPTURE),
        text(TAG_SOP_INSTANCE, VR::UI, &capture.instance),
        text(TAG_STUDY_INSTANCE, VR::UI, &capture.source_study),
        text(TAG_SERIES_INSTANCE, VR::UI, &capture.series),
        text(TAG_SERIES_NUMBER, VR::IS, ""),
        text(TAG_INSTANCE_NUMBER, VR::IS, "1"),
        text(TAG_PATIENT_ORIENTATION, VR::CS, ""),
        text(TAG_CONVERSION_TYPE, VR::CS, "WSD"),
        text(TAG_IMAGE_TYPE, VR::CS, "DERIVED\\SECONDARY"),
        seq(TAG_SOURCE_IMAGE_SEQUENCE, sources),
        us(TAG_SAMPLES_PER_PIXEL, u16::try_from(samples).ok()?),
        text(TAG_PHOTOMETRIC, VR::CS, &capture.format),
    ]);
    if samples == 3 {
        dataset.push(us(TAG_PLANAR_CONFIGURATION, 0));
    }
    dataset.extend([us(TAG_ROWS, rows), us(TAG_COLUMNS, columns)]);
    if let Some(pair) = aspect {
        dataset.push(text(
            TAG_PIXEL_ASPECT_RATIO,
            VR::IS,
            &format!("{}\\{}", pair.first()?, pair.get(1)?),
        ));
    }
    dataset.extend([
        us(TAG_BITS_ALLOCATED, 8),
        us(TAG_BITS_STORED, 8),
        us(TAG_HIGH_BIT, 7),
        us(TAG_PIXEL_REPRESENTATION, 0),
        bytes(TAG_PIXEL_DATA, VR::OB, pixels.to_vec()),
    ]);
    let object = object(dataset);
    part10(object, SOP_SECONDARY_CAPTURE, &capture.instance)
}

// ---------------------------------------------------------------------------
// TID 2010 row 8 to 10 classification
// ---------------------------------------------------------------------------

const IMAGE_CLASSES: &[&str] = &[
    "1.2.840.10008.5.1.4.1.1.1",
    "1.2.840.10008.5.1.4.1.1.1.1",
    "1.2.840.10008.5.1.4.1.1.1.1.1",
    "1.2.840.10008.5.1.4.1.1.1.2",
    "1.2.840.10008.5.1.4.1.1.1.2.1",
    "1.2.840.10008.5.1.4.1.1.1.3",
    "1.2.840.10008.5.1.4.1.1.1.3.1",
    "1.2.840.10008.5.1.4.1.1.2",
    "1.2.840.10008.5.1.4.1.1.2.3",
    "1.2.840.10008.5.1.4.1.1.2.1",
    "1.2.840.10008.5.1.4.1.1.2.4",
    "1.2.840.10008.5.1.4.1.1.2.2",
    "1.2.840.10008.5.1.4.1.1.2.5",
    "1.2.840.10008.5.1.4.1.1.3.1",
    "1.2.840.10008.5.1.4.1.1.4",
    "1.2.840.10008.5.1.4.1.1.4.1",
    "1.2.840.10008.5.1.4.1.1.4.3",
    "1.2.840.10008.5.1.4.1.1.4.4",
    "1.2.840.10008.5.1.4.1.1.6.1",
    "1.2.840.10008.5.1.4.1.1.6.2",
    "1.2.840.10008.5.1.4.1.1.6.3",
    "1.2.840.10008.5.1.4.1.1.7",
    "1.2.840.10008.5.1.4.1.1.7.1",
    "1.2.840.10008.5.1.4.1.1.7.2",
    "1.2.840.10008.5.1.4.1.1.7.3",
    "1.2.840.10008.5.1.4.1.1.7.4",
    "1.2.840.10008.5.1.4.1.1.12.1",
    "1.2.840.10008.5.1.4.1.1.12.1.1",
    "1.2.840.10008.5.1.4.1.1.12.2",
    "1.2.840.10008.5.1.4.1.1.12.2.1",
    "1.2.840.10008.5.1.4.1.1.13.1.1",
    "1.2.840.10008.5.1.4.1.1.13.1.2",
    "1.2.840.10008.5.1.4.1.1.13.1.3",
    "1.2.840.10008.5.1.4.1.1.13.1.4",
    "1.2.840.10008.5.1.4.1.1.13.1.5",
    "1.2.840.10008.5.1.4.1.1.14.1",
    "1.2.840.10008.5.1.4.1.1.14.2",
    "1.2.840.10008.5.1.4.1.1.20",
    "1.2.840.10008.5.1.4.1.1.30",
    "1.2.840.10008.5.1.4.1.1.66.4",
    "1.2.840.10008.5.1.4.1.1.66.7",
    "1.2.840.10008.5.1.4.1.1.77.1.1",
    "1.2.840.10008.5.1.4.1.1.77.1.1.1",
    "1.2.840.10008.5.1.4.1.1.77.1.2",
    "1.2.840.10008.5.1.4.1.1.77.1.2.1",
    "1.2.840.10008.5.1.4.1.1.77.1.3",
    "1.2.840.10008.5.1.4.1.1.77.1.4",
    "1.2.840.10008.5.1.4.1.1.77.1.4.1",
    "1.2.840.10008.5.1.4.1.1.77.1.5.1",
    "1.2.840.10008.5.1.4.1.1.77.1.5.2",
    "1.2.840.10008.5.1.4.1.1.77.1.5.4",
    "1.2.840.10008.5.1.4.1.1.77.1.5.5",
    "1.2.840.10008.5.1.4.1.1.77.1.5.6",
    "1.2.840.10008.5.1.4.1.1.77.1.5.7",
    "1.2.840.10008.5.1.4.1.1.77.1.5.8",
    "1.2.840.10008.5.1.4.1.1.77.1.6",
    "1.2.840.10008.5.1.4.1.1.77.1.7",
    "1.2.840.10008.5.1.4.1.1.77.1.8",
    "1.2.840.10008.5.1.4.1.1.77.1.9",
    "1.2.840.10008.5.1.4.1.1.81.1",
    "1.2.840.10008.5.1.4.1.1.82.1",
    "1.2.840.10008.5.1.4.1.1.128",
    "1.2.840.10008.5.1.4.1.1.130",
    "1.2.840.10008.5.1.4.1.1.128.1",
    "1.2.840.10008.5.1.4.1.1.481.1",
    "1.2.840.10008.5.1.4.1.1.481.2",
    "1.2.840.10008.5.1.4.1.1.481.23",
    "1.2.840.10008.5.1.4.1.1.481.24",
    "1.2.840.10008.5.1.4.1.1.66.8",
    "1.2.840.10008.5.1.1.29",
    "1.2.840.10008.5.1.1.30",
    "1.2.840.10008.5.1.4.1.1.3",
    "1.2.840.10008.5.1.4.1.1.5",
    "1.2.840.10008.5.1.4.1.1.6",
    "1.2.840.10008.5.1.4.1.1.12.3",
    "1.2.840.10008.5.1.4.1.1.77.1",
    "1.2.840.10008.5.1.4.1.1.77.2",
];

const WAVEFORM_CLASSES: &[&str] = &[
    "1.2.840.10008.5.1.4.1.1.9.1.1",
    "1.2.840.10008.5.1.4.1.1.9.1.2",
    "1.2.840.10008.5.1.4.1.1.9.1.3",
    "1.2.840.10008.5.1.4.1.1.9.1.4",
    "1.2.840.10008.5.1.4.1.1.9.2.1",
    "1.2.840.10008.5.1.4.1.1.9.3.1",
    "1.2.840.10008.5.1.4.1.1.9.4.1",
    "1.2.840.10008.5.1.4.1.1.9.4.2",
    "1.2.840.10008.5.1.4.1.1.9.5.1",
    "1.2.840.10008.5.1.4.1.1.9.6.1",
    "1.2.840.10008.5.1.4.1.1.9.6.2",
    "1.2.840.10008.5.1.4.1.1.9.7.1",
    "1.2.840.10008.5.1.4.1.1.9.7.2",
    "1.2.840.10008.5.1.4.1.1.9.7.3",
    "1.2.840.10008.5.1.4.1.1.9.7.4",
    "1.2.840.10008.5.1.4.1.1.9.8.1",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn code(scheme: &str, value: &str, meaning: &str) -> Concept {
        Concept {
            scheme: scheme.to_owned(),
            value: value.to_owned(),
            meaning: meaning.to_owned(),
        }
    }

    fn num(value: f64) -> ContentItem {
        ContentItem {
            relationship: None,
            value_type: "NUM".to_owned(),
            concept: code("SCT", "410668003", "Length"),
            children: Vec::new(),
            text: None,
            number: Some(value),
            unit: Some("mm".to_owned()),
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
    fn writes_and_reads_one_num() {
        let source = TidSource {
            study: "1.2.3.4.5".to_owned(),
            series: "1.2.3.4.6".to_owned(),
            sop_class: "1.2.840.10008.5.1.4.1.1.2".to_owned(),
            sop_instance: "1.2.3.4.7".to_owned(),
        };
        let bytes = write_tid1500(&[num(12.5)], &source, "2.25.10", "2.25.11").unwrap_or_default();
        assert!(!bytes.is_empty());
        // PS3.6 Table 6-1: (0008,0115) Coding Scheme Name and (0008,0116)
        // Coding Scheme Responsible Organization are both ST. The emitted file
        // is Explicit VR Little Endian, so each tag is followed by its VR.
        for tag in [[0x08_u8, 0x00, 0x15, 0x01], [0x08, 0x00, 0x16, 0x01]] {
            let vr = bytes
                .windows(tag.len())
                .position(|window| window == tag.as_slice())
                .and_then(|offset| bytes.get(offset + tag.len()..offset + tag.len() + 2));
            assert_eq!(vr, Some(&b"ST"[..]));
        }
        let loaded = read_tid1500(&bytes).unwrap_or_default();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded.first().and_then(|item| item.number), Some(12.5));
        assert_eq!(
            loaded.first().and_then(|item| item.unit.as_deref()),
            Some("mm")
        );
    }

    #[test]
    fn typed_measurements_reach_the_tid1500_writer() -> TestResult {
        use crate::{MeasurementConcept, MeasurementUnit, measurement_item};

        for (concept, unit, expected_concept, expected_unit) in [
            (
                MeasurementConcept::Length,
                MeasurementUnit::Millimeter,
                "410668003",
                "mm",
            ),
            (
                MeasurementConcept::Area,
                MeasurementUnit::SquareCentimeter,
                "42798000",
                "cm2",
            ),
            (
                MeasurementConcept::Volume,
                MeasurementUnit::CubicMicrometer,
                "118565006",
                "um3",
            ),
        ] {
            let item = measurement_item(concept, unit, 12.5).ok_or("typed measurement")?;
            let bytes = write_tid1500(&[item], &tid_source(), "2.25.10", "2.25.11")
                .ok_or("typed report write")?;
            let decoded = read_tid1500(&bytes).ok_or("typed report read")?;
            let item = decoded.first().ok_or("typed NUM read")?;
            assert_eq!(item.concept.scheme, "SCT");
            assert_eq!(item.concept.value, expected_concept);
            assert_eq!(item.unit.as_deref(), Some(expected_unit));
            assert_eq!(item.number, Some(12.5));
            assert!(bytes.windows(4).any(|window| window == b"UCUM"));
        }
        let mut supplied = num(7.5);
        supplied.concept = code("99TEST", "OTHER", "External measurement");
        supplied.unit = Some("s".to_owned());
        let bytes = write_tid1500(&[supplied.clone()], &tid_source(), "2.25.10", "2.25.11")
            .ok_or("free-form report write")?;
        assert_eq!(read_tid1500(&bytes), Some(vec![supplied]));
        Ok(())
    }

    fn tid_source() -> TidSource {
        TidSource {
            study: "1.2.3.4.5".to_owned(),
            series: "1.2.3.4.6".to_owned(),
            sop_class: "1.2.840.10008.5.1.4.1.1.2".to_owned(),
            sop_instance: "1.2.3.4.7".to_owned(),
        }
    }

    /// One NUM whose concept meaning holds a two-byte and a three-byte
    /// character, and whose unit holds a two-byte one.
    fn non_ascii_num(value: f64) -> ContentItem {
        let mut item = num(value);
        item.concept.meaning = "Lésion 肺".to_owned();
        item.unit = Some("µg".to_owned());
        item
    }

    /// The error a test reports when an expectation it cannot state as an
    /// assertion does not hold. Every test here returns it rather than
    /// panicking on an absent value, so a missing result is named.
    type TestResult = Result<(), &'static str>;

    fn charset_header() -> [u8; 6] {
        [0x08, 0x00, 0x05, 0x00, b'C', b'S']
    }

    /// The file with its Specific Character Set element taken out, which is
    /// the shape this package wrote before the writer named a set.
    fn without_charset(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
        let header = charset_header();
        let search = bytes
            .get(132..)
            .ok_or("the file is shorter than its preamble")?;
        let offset = search
            .windows(header.len())
            .position(|window| window == header)
            .ok_or("the writer declared no character set")?;
        let at = 132 + offset;
        let length_bytes = bytes
            .get(at + 6..at + 8)
            .ok_or("the character set element's length field is truncated")?;
        let length = usize::from(u16::from_le_bytes(
            <[u8; 2]>::try_from(length_bytes).map_err(|_| "the length field is not two bytes")?,
        ));
        let mut out = bytes
            .get(..at)
            .ok_or("the character set element starts past the file")?
            .to_vec();
        let tail = bytes
            .get(at + 8 + length..)
            .ok_or("the character set element's value runs past the file")?;
        out.extend_from_slice(tail);
        Ok(out)
    }

    /// The file with another writer's Implementation Class UID, PS3.10
    /// Table 7.1-1, so it is not identifiable as this package's own output.
    fn with_other_implementation(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
        let replacement = format!("2.25.{}", "1".repeat(39));
        if replacement.len() != IMPLEMENTATION_CLASS.len() {
            return Err("the replacement UID is not the implementation class UID's length");
        }
        let mut out = bytes.to_vec();
        let at = out
            .windows(IMPLEMENTATION_CLASS.len())
            .position(|window| window == IMPLEMENTATION_CLASS.as_bytes())
            .ok_or("the meta does not name Ocelli")?;
        let slot = out
            .get_mut(at..at + IMPLEMENTATION_CLASS.len())
            .ok_or("the implementation class UID runs past the file")?;
        slot.copy_from_slice(replacement.as_bytes());
        Ok(out)
    }

    /// The one NUM both readers must report from a file this package wrote,
    /// with every string decoded as UTF-8, PS3.3 C.12.1.1.2.
    fn assert_reads_one_utf8_num(bytes: &[u8]) -> TestResult {
        let loaded = read_tid1500(bytes).ok_or("the reader refused its own output")?;
        if loaded.len() != 1 {
            return Err("the reader did not report exactly one NUM");
        }
        let item = loaded.first().ok_or("the reader reported no NUM")?;
        assert_eq!(item.concept.meaning, "Lésion 肺");
        assert_eq!(item.unit.as_deref(), Some("µg"));

        let groups =
            read_tid1500_groups(bytes).ok_or("the grouped reader refused its own output")?;
        assert_eq!(groups.unread, 0);
        assert_eq!(groups.groups.len(), 1);
        let child = groups
            .groups
            .first()
            .ok_or("the grouped reader reported no measurement group")?
            .children
            .first()
            .ok_or("the measurement group held no NUM")?;
        assert_eq!(child.value_type, "NUM");
        assert_eq!(child.concept.meaning, "Lésion 肺");
        assert_eq!(child.unit.as_deref(), Some("µg"));
        Ok(())
    }

    #[test]
    fn declares_utf8_for_a_non_ascii_basic_report() -> TestResult {
        // PS3.3 C.12.1.1.2: a value outside the default repertoire needs a
        // Specific Character Set, and ISO_IR 192 is UTF-8 for every string
        // of the data set, sequence items included.
        let bytes = write_tid1500(&[non_ascii_num(3.5)], &tid_source(), "2.25.10", "2.25.11")
            .ok_or("the writer refused a non-ASCII basic report")?;
        let header = charset_header();
        if !bytes.windows(header.len()).any(|window| window == header) {
            return Err("the writer declared no character set");
        }
        if !bytes
            .windows(b"ISO_IR 192".len())
            .any(|window| window == &b"ISO_IR 192"[..])
        {
            return Err("the writer declared a set other than ISO_IR 192");
        }

        assert_reads_one_utf8_num(&bytes)
    }

    #[test]
    fn keeps_ascii_basic_output_undeclared() -> TestResult {
        // The legacy acceptance lane compares the shape of an ASCII report,
        // so the writer adds the element only when a value needs it.
        let bytes = write_tid1500(&[num(12.5)], &tid_source(), "2.25.10", "2.25.11")
            .ok_or("the writer refused an ASCII basic report")?;
        let header = charset_header();
        if bytes.windows(header.len()).any(|window| window == header) {
            return Err("the writer declared a character set for an ASCII report");
        }
        if read_tid1500(&bytes)
            .ok_or("the reader refused its own ASCII output")?
            .len()
            != 1
        {
            return Err("the reader did not report exactly one NUM");
        }
        let groups =
            read_tid1500_groups(&bytes).ok_or("the grouped reader refused its own ASCII output")?;
        assert_eq!(groups.unread, 0);
        Ok(())
    }

    #[test]
    fn reads_a_legacy_ocelli_basic_report_without_a_declared_set() -> TestResult {
        // Every file this package wrote before the writer named a set holds
        // UTF-8, and the meta still names Ocelli, so both readers take it.
        let bytes = write_tid1500(&[non_ascii_num(3.5)], &tid_source(), "2.25.10", "2.25.11")
            .ok_or("the writer refused a non-ASCII basic report")?;
        let legacy = without_charset(&bytes)?;

        assert_reads_one_utf8_num(&legacy)
    }

    #[test]
    fn refuses_to_guess_an_undeclared_set_from_another_writer() -> TestResult {
        // An undeclared set in a file that does not name Ocelli keeps the
        // default repertoire, PS3.3 C.12.1.1.2, so the grouped reader counts
        // the group unread rather than showing it wrong.
        let bytes = write_tid1500(&[non_ascii_num(3.5)], &tid_source(), "2.25.10", "2.25.11")
            .ok_or("the writer refused a non-ASCII basic report")?;
        let foreign = with_other_implementation(&without_charset(&bytes)?)?;
        let loaded = read_tid1500(&foreign).ok_or("the reader refused the foreign envelope")?;
        assert_eq!(loaded.len(), 1);
        assert_ne!(
            loaded
                .first()
                .ok_or("the reader reported no NUM")?
                .concept
                .meaning,
            "Lésion 肺"
        );
        let groups = read_tid1500_groups(&foreign)
            .ok_or("the grouped reader refused the foreign envelope")?;
        assert_eq!(groups.unread, 1);
        assert!(groups.groups.is_empty());
        Ok(())
    }

    fn pixel_length(bytes: &[u8]) -> Option<usize> {
        let header = [0xE0, 0x7F, 0x10, 0x00, b'O', b'B', 0x00, 0x00];
        let at = bytes
            .windows(header.len())
            .position(|window| window == header)?;
        let length: [u8; 4] = bytes.get(at + 8..at + 12)?.try_into().ok()?;
        usize::try_from(u32::from_le_bytes(length)).ok()
    }

    #[test]
    fn pads_odd_pixel_data_and_reads_it_back() {
        let request = SecondaryCaptureRequest {
            study: "2.25.21".to_owned(),
            series: "2.25.22".to_owned(),
            instance: "2.25.20".to_owned(),
            columns: 3,
            rows: 1,
        };
        let bytes = write_secondary_capture(&request, &[7, 8, 9]).unwrap_or_default();
        assert_eq!(pixel_length(&bytes), Some(4));
        let packed = read_secondary_capture(&bytes).unwrap_or_default();
        assert_eq!(packed, vec![3_u8, 0, 0, 0, 1, 0, 0, 0, 7, 8, 9]);
    }

    #[test]
    fn basic_capture_raster_ceiling_is_readable_at_the_boundary() {
        let request = SecondaryCaptureRequest {
            study: "2.25.21".to_owned(),
            series: "2.25.22".to_owned(),
            instance: "2.25.20".to_owned(),
            columns: 8192,
            rows: 8192,
        };
        let pixels = vec![0_u8; DOCUMENT_BASIC_PIXELS_MAX];
        let bytes = write_secondary_capture(&request, &pixels).unwrap_or_default();
        assert!(!bytes.is_empty());
        assert!(bytes.len() <= DOCUMENT_FILE_MAX);
        let packed = read_secondary_capture(&bytes).unwrap_or_default();
        assert_eq!(packed.len(), 8 + DOCUMENT_BASIC_PIXELS_MAX);
        assert_eq!(packed.get(0..4), Some(&[0_u8, 32, 0, 0][..]));
        assert_eq!(packed.get(4..8), Some(&[0_u8, 32, 0, 0][..]));

        // One row over the ceiling is refused even though the buffer matches
        // the shape, and the valid write still succeeds afterwards.
        let oversized_request = SecondaryCaptureRequest {
            columns: 8193,
            ..request.clone()
        };
        let oversized = vec![0_u8; 8193 * 8192];
        assert!(write_secondary_capture(&oversized_request, &oversized).is_none());
        let retry = write_secondary_capture(&request, &pixels).unwrap_or_default();
        assert_eq!(retry.len(), bytes.len());
    }

    #[test]
    fn zero_dimensions_are_refused() {
        let request = SecondaryCaptureRequest {
            study: "2.25.21".to_owned(),
            series: "2.25.22".to_owned(),
            instance: "2.25.20".to_owned(),
            columns: 0,
            rows: 1,
        };
        assert!(write_secondary_capture(&request, &[]).is_none());
    }

    #[test]
    fn uid_rules_match_the_documented_grammar() {
        assert!(dicom_uid("1.2.840.10008.5.1.4.1.1.2"));
        assert!(!dicom_uid("1.2..3"));
        assert!(!dicom_uid("01.2"));
        assert!(!dicom_uid(".1.2"));
        assert!(new_capture_uid("2.25.0"));
        assert!(!new_capture_uid(
            "2.25.340282366920938463463374607431768211456"
        ));
    }

    #[test]
    fn ds_text_fits_sixteen_bytes_and_reads_back_finite() {
        let values = [
            f64::MAX,
            -f64::MAX,
            f64::MIN_POSITIVE,
            -f64::MIN_POSITIVE,
            -1.234_567_890_1e-123,
            1.234_567_890_1e-123,
            1e21,
            -1e21,
            1.234_567_890_123_456_7e-5,
            -9.999_999_999_999_999e307,
        ];
        for value in values {
            let text = format_ds(value);
            assert!(
                text.len() <= DS_MAX_CHARS,
                "{value:?} wrote {} bytes: {text}",
                text.len()
            );
            let parsed = text.parse::<f64>().unwrap_or(f64::NAN);
            assert!(
                parsed.is_finite(),
                "{value:?} read back as {parsed:?} from {text}"
            );
            assert_eq!(
                parsed.is_sign_negative(),
                value.is_sign_negative(),
                "{value:?} lost its sign in {text}"
            );
        }
        assert_eq!(format_ds(0.0), "0");
        assert_eq!(format_ds(-0.0), "0");
    }

    #[test]
    fn fl_coordinates_beyond_f32_are_refused() {
        assert!(valid_points(
            &[vec![1.0e38, -1.0e38]],
            2,
            "POINT",
            finite_fl
        ));
        assert!(!valid_points(&[vec![1.0e39, 0.0]], 2, "POINT", finite_fl));
        assert!(!valid_points(&[vec![f64::MAX, 0.0]], 2, "POINT", finite_fl));
        assert!(!valid_points(
            &[vec![f64::INFINITY, 0.0]],
            2,
            "POINT",
            finite_fl
        ));
    }

    #[test]
    fn aggregate_element_limit_refuses_a_flat_flood() {
        let mut bytes = Vec::new();
        for _ in 0..=DOCUMENT_ELEMENT_LIMIT {
            // (0010,0010) LO with a zero length: eight bytes per element.
            bytes.extend_from_slice(&[0x10, 0x00, 0x10, 0x00, b'L', b'O', 0x00, 0x00]);
        }
        let mut reader = Reader::new(&bytes, true, true);
        assert!(reader.dataset(None, &mut Budget::default()).is_none());
    }

    #[test]
    fn aggregate_item_limit_refuses_a_sequence_flood() {
        let mut bytes = Vec::new();
        // (0040,A730) SQ with undefined length.
        bytes.extend_from_slice(&[
            0x40, 0x00, 0x30, 0xA7, b'S', b'Q', 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF,
        ]);
        for _ in 0..=DOCUMENT_ITEM_LIMIT {
            // An empty item, (FFFE,E000) with a zero length.
            bytes.extend_from_slice(&[0xFE, 0xFF, 0x00, 0xE0, 0x00, 0x00, 0x00, 0x00]);
        }
        // Sequence Delimitation Item, (FFFE,E0DD) with a zero length.
        bytes.extend_from_slice(&[0xFE, 0xFF, 0xDD, 0xE0, 0x00, 0x00, 0x00, 0x00]);
        let mut reader = Reader::new(&bytes, true, true);
        assert!(reader.dataset(None, &mut Budget::default()).is_none());
    }
}
