//! Borrowed per-frame geometry for an acquired image source.

use crate::frame_geometry::{GeometryValue, parse_decimal_components};
use crate::parse::overlay::{ByteOrder, DataSet, Element, Items, Part10};
use crate::{DuplicateSources, FrameGeometry, FunctionalGroupSource, Tag, VR, is_valid_uid};

const SOP_CLASS: Tag = Tag(0x0008, 0x0016);
const SOP_INSTANCE: Tag = Tag(0x0008, 0x0018);
const STUDY_INSTANCE: Tag = Tag(0x0020, 0x000D);
const SERIES_INSTANCE: Tag = Tag(0x0020, 0x000E);
const LOSSY: Tag = Tag(0x0028, 0x2110);
const LOSSY_RATIO: Tag = Tag(0x0028, 0x2112);
const LOSSY_METHOD: Tag = Tag(0x0028, 0x2114);
const FRAME_OF_REFERENCE: Tag = Tag(0x0020, 0x0052);
const ROWS: Tag = Tag(0x0028, 0x0010);
const COLUMNS: Tag = Tag(0x0028, 0x0011);
const NUMBER_OF_FRAMES: Tag = Tag(0x0028, 0x0008);
const SHARED_GROUPS: Tag = Tag(0x5200, 0x9229);
const PER_FRAME_GROUPS: Tag = Tag(0x5200, 0x9230);
const PLANE_POSITION: Tag = Tag(0x0020, 0x9113);
const PLANE_ORIENTATION: Tag = Tag(0x0020, 0x9116);
const PIXEL_MEASURES: Tag = Tag(0x0028, 0x9110);
const IMAGE_POSITION: Tag = Tag(0x0020, 0x0032);
const IMAGE_ORIENTATION: Tag = Tag(0x0020, 0x0037);
const PIXEL_SPACING: Tag = Tag(0x0028, 0x0030);
const IMAGER_PIXEL_SPACING: Tag = Tag(0x0018, 0x1164);
const SLICE_THICKNESS: Tag = Tag(0x0018, 0x0050);
const SPACING_BETWEEN_SLICES: Tag = Tag(0x0018, 0x0088);

/// One opened file's identity and a forward cursor for sorted frame requests.
///
/// The caller keeps the indexed Part 10 owner alive through all lookups.
pub struct SourceGeometry<'a> {
    sop_class: &'a str,
    sop_instance: &'a str,
    frame_of_reference: &'a str,
    top: DataSet<'a>,
    shared: Option<DataSet<'a>>,
    per_frame: Option<Items<'a>>,
    next_frame: usize,
    frame_count: usize,
    syntax: &'static str,
    rows: u16,
    columns: u16,
    imager: Option<[f64; 2]>,
}

/// Source Study/Series identity and loss history for a derived image.
#[derive(Debug, Clone, Copy)]
pub struct SourceExportMetadata<'a> {
    /// Study Instance UID from the exact acquired dataset.
    pub study: &'a str,
    /// Series Instance UID from the exact acquired dataset.
    pub series: &'a str,
    /// Declared frame count, including an ordinary image's implicit one frame.
    pub frames: usize,
    /// The source carried a Number of Frames attribute.
    pub explicit_frames: bool,
    /// Lossy history, with unavailable evidence represented as `None`.
    pub lossy: Option<bool>,
    /// Source Lossy Image Compression Ratio value.
    pub ratio: Option<&'a str>,
    /// Source Lossy Image Compression Method value.
    pub method: Option<&'a str>,
}

impl<'a> SourceExportMetadata<'a> {
    /// Interpret the loss flag consistently for indexed and decoded sources.
    ///
    /// A known lossless encoding with absent history is admitted. Other
    /// encodings require an explicit history flag before deriving a new image.
    #[must_use]
    pub fn loss_flag(syntax: &str, value: Option<&str>) -> Option<bool> {
        let lossless_syntax = matches!(
            syntax,
            "1.2.840.10008.1.2"
                | "1.2.840.10008.1.2.1"
                | "1.2.840.10008.1.2.1.99"
                | "1.2.840.10008.1.2.2"
                | "1.2.840.10008.1.2.5"
                | "1.2.840.10008.1.2.4.57"
                | "1.2.840.10008.1.2.4.70"
                | "1.2.840.10008.1.2.4.80"
                | "1.2.840.10008.1.2.4.90"
                | "1.2.840.10008.1.2.4.92"
                | "1.2.840.10008.1.2.4.110"
                | "1.2.840.10008.1.2.4.201"
                | "1.2.840.10008.1.2.4.202"
        );
        match value {
            Some("01") => Some(true),
            Some("00") => Some(false),
            None if lossless_syntax => Some(false),
            _ => None,
        }
    }
}

impl<'a> SourceGeometry<'a> {
    pub(crate) fn new(part10: &'a Part10<'_>) -> Option<Self> {
        let top = part10.data_set();
        let envelope = part10.envelope();
        let sop_class = uid(top.get(SOP_CLASS)?)?;
        let sop_instance = uid(top.get(SOP_INSTANCE)?)?;
        let frame_of_reference = uid(top.get(FRAME_OF_REFERENCE)?)?;
        if sop_class != envelope.sop_class_uid()
            || sop_instance != envelope.sop_instance_uid()
            || matches!(
                sop_class,
                "1.2.840.10008.5.1.4.1.1.66.4"
                    | "1.2.840.10008.5.1.4.1.1.66.5"
                    | "1.2.840.10008.5.1.4.1.1.66.7"
                    | "1.2.840.10008.5.1.4.1.1.481.3"
            )
        {
            return None;
        }
        let order = part10.byte_order();
        let rows = unsigned_short(top.get(ROWS)?, order)?;
        let columns = unsigned_short(top.get(COLUMNS)?, order)?;
        let frame_count = match top.get(NUMBER_OF_FRAMES) {
            Some(element) => frame_count(element)?,
            None => 1,
        };
        let shared = if let Some(element) = top.get(SHARED_GROUPS) {
            let mut items = element.items()?;
            if items.len() > 1 {
                return None;
            }
            items.next()
        } else {
            None
        };
        let per_frame = if let Some(element) = top.get(PER_FRAME_GROUPS) {
            let items = element.items()?;
            if items.len() != frame_count {
                return None;
            }
            Some(items)
        } else {
            None
        };
        let imager = if let Some(element) = top.get(IMAGER_PIXEL_SPACING) {
            Some(decimals(element, IMAGER_PIXEL_SPACING)?)
        } else {
            None
        };
        Some(Self {
            sop_class,
            sop_instance,
            frame_of_reference,
            top,
            shared,
            per_frame,
            next_frame: 0,
            frame_count,
            syntax: envelope.transfer_syntax().uid(),
            rows,
            columns,
            imager,
        })
    }

    /// Borrow the SOP Class, SOP Instance and Frame of Reference UIDs, in that order.
    #[must_use]
    pub const fn identity(&self) -> [&'a str; 3] {
        [self.sop_class, self.sop_instance, self.frame_of_reference]
    }

    /// Borrow derivation metadata from the same indexed source dataset.
    ///
    /// Returns `None` when the Study or Series Instance UID is unavailable.
    #[must_use]
    pub fn export_metadata(&self) -> Option<SourceExportMetadata<'a>> {
        let text = |tag, vr| {
            let element = self.top.get(tag)?;
            if element.vr() != vr {
                return None;
            }
            let text = std::str::from_utf8(element.value()?)
                .ok()?
                .trim_matches(' ');
            (!text.is_empty()).then_some(text)
        };
        let raw_loss = self.top.get(LOSSY);
        let lossy = match (raw_loss, text(LOSSY, VR::CS)) {
            (Some(_), None) => None,
            (_, value) => SourceExportMetadata::loss_flag(self.syntax, value),
        };
        Some(SourceExportMetadata {
            study: uid(self.top.get(STUDY_INSTANCE)?)?,
            series: uid(self.top.get(SERIES_INSTANCE)?)?,
            frames: self.frame_count,
            explicit_frames: self.top.get(NUMBER_OF_FRAMES).is_some(),
            lossy,
            ratio: text(LOSSY_RATIO, VR::DS),
            method: text(LOSSY_METHOD, VR::CS),
        })
    }

    /// Resolve an exact zero-based frame. Call once per frame in ascending order.
    /// Returns `None` for an out-of-order request or unavailable geometry.
    pub fn geometry(&mut self, frame: usize) -> Option<FrameGeometry> {
        if frame >= self.frame_count {
            return None;
        }
        let skip = frame.checked_sub(self.next_frame)?;
        let current = match self.per_frame.as_mut() {
            Some(items) => Some(items.nth(skip)?),
            None => None,
        };
        self.next_frame = frame + 1;
        let groups = FrameGroups {
            top: self.top,
            shared: self.shared,
            current,
            frame,
        };
        let position = groups.resolve(PLANE_POSITION, IMAGE_POSITION)??;
        let orientation = groups.resolve(PLANE_ORIENTATION, IMAGE_ORIENTATION)??;
        let spacing = groups.resolve(PIXEL_MEASURES, PIXEL_SPACING)??;
        let thickness = groups
            .resolve::<1>(PIXEL_MEASURES, SLICE_THICKNESS)?
            .map(|value| {
                let [scalar] = value.values;
                scalar
            });
        let between_slices = groups
            .resolve::<1>(PIXEL_MEASURES, SPACING_BETWEEN_SLICES)?
            .map(|value| {
                let [scalar] = value.values;
                scalar
            });
        FrameGeometry::from_native_geometry(
            self.rows,
            self.columns,
            position,
            orientation,
            spacing,
            self.imager,
        )
        .ok()
        .map(|geometry| geometry.with_native_slice_spacing(thickness, between_slices))
    }
}

struct FrameGroups<'a> {
    top: DataSet<'a>,
    shared: Option<DataSet<'a>>,
    current: Option<DataSet<'a>>,
    frame: usize,
}

impl FrameGroups<'_> {
    // Outer None denotes unusable group structure or a malformed selected
    // value. Inner None denotes an attribute absent from every source.
    fn resolve<const N: usize>(&self, group: Tag, tag: Tag) -> Option<Option<GeometryValue<N>>> {
        use FunctionalGroupSource::{PerFrame, Shared, TopLevel};
        let current = group_attribute(self.current, group, tag)?;
        let shared = group_attribute(self.shared, group, tag)?;
        let top = self.top.get(tag);
        let mut duplicates = DuplicateSources::default();
        let (element, source) = if let Some(element) = current {
            if shared.is_some() {
                duplicates = duplicates.with(Shared);
            }
            if top.is_some() {
                duplicates = duplicates.with(TopLevel);
            }
            (element, PerFrame(self.frame))
        } else if let Some(element) = shared {
            if top.is_some() {
                duplicates = duplicates.with(TopLevel);
            }
            (element, Shared)
        } else if let Some(element) = top {
            (element, TopLevel)
        } else {
            return Some(None);
        };
        Some(Some(GeometryValue {
            values: decimals(element, tag)?,
            source,
            duplicates,
        }))
    }
}

fn group_attribute<'a>(
    scope: Option<DataSet<'a>>,
    group: Tag,
    tag: Tag,
) -> Option<Option<Element<'a>>> {
    let Some(group) = scope.and_then(|item| item.get(group)) else {
        return Some(None);
    };
    let mut items = group.items()?;
    if items.len() != 1 {
        return None;
    }
    Some(items.next()?.get(tag))
}

fn unsigned_short(element: Element<'_>, order: ByteOrder) -> Option<u16> {
    let bytes = element.value()?;
    if element.vr() != VR::US || bytes.len() != size_of::<u16>() {
        return None;
    }
    order.u16(bytes)
}

fn frame_count(element: Element<'_>) -> Option<usize> {
    let text = std::str::from_utf8(element.value()?).ok()?;
    if element.vr() != VR::IS || text.len() > 12 {
        return None;
    }
    let frames = text.trim_matches(' ').parse::<i32>().ok()?;
    usize::try_from(frames).ok().filter(|&frames| frames > 0)
}

fn uid(element: Element<'_>) -> Option<&str> {
    if element.vr() != VR::UI {
        return None;
    }
    let text = std::str::from_utf8(element.value()?).ok()?;
    let trimmed = text.strip_suffix('\0').unwrap_or(text);
    is_valid_uid(trimmed).then_some(trimmed)
}

fn decimals<const N: usize>(element: Element<'_>, tag: Tag) -> Option<[f64; N]> {
    if element.vr() != VR::DS {
        return None;
    }
    let fields = std::str::from_utf8(element.value()?).ok()?.split('\\');
    parse_decimal_components(fields, tag).ok()
}

#[cfg(test)]
mod tests {
    use dicom_core::{DataElement, DicomValue, Length, PrimitiveValue};
    use dicom_object::{FileMetaTableBuilder, InMemDicomObject};
    use ocelli_core::{Index, Pt};

    use super::*;
    use crate::parse::overlay::Envelope;
    use crate::{MultiframeMetadata, SpacingRelationship, parse_part10, project_metadata};

    const CT: &str = "1.2.840.10008.5.1.4.1.1.2";
    const ENHANCED_CT: &str = "1.2.840.10008.5.1.4.1.1.2.1";
    const INSTANCE: &str = "2.25.2516801";
    const FOR_UID: &str = "2.25.2516802";
    const NATIVE_SYNTAXES: [&str; 3] = [
        "1.2.840.10008.1.2",
        "1.2.840.10008.1.2.1",
        "1.2.840.10008.1.2.2",
    ];

    #[test]
    fn classic_borrowed_source_has_same_geometry_in_each_native_byte_order()
    -> Result<(), Box<dyn std::error::Error>> {
        // PS3.3 C.7.6.2.1.1: IPP (10,20,30), axial direction and
        // [2,0.5] row/column spacing give (12,26,30) at column 4, row 3.
        for syntax in NATIVE_SYNTAXES {
            let bytes = fixture(syntax, false)?;
            let indexed = Envelope::read(&bytes)?
                .index_source(32_768)
                .map_err(|_| "source index refused")?;
            let mut source = SourceGeometry::new(&indexed).ok_or("classic source identity")?;
            assert_eq!(source.identity(), [CT, INSTANCE, FOR_UID]);
            let parsed = parse_part10(&bytes)?;
            let metadata = project_metadata(&parsed)?;
            let conventional = MultiframeMetadata::new(&metadata)?;
            let borrowed = source.geometry(0).ok_or("classic source frame")?;
            assert_eq!(borrowed, FrameGeometry::derive(&conventional, 0)?);
            assert_eq!(
                borrowed.spacing().relationship(),
                SpacingRelationship::Calibrated
            );
            let point = borrowed
                .index_to_world()
                .apply(Pt::<Index>::new(4.0, 3.0, 0.0));
            assert_eq!(
                [point.x, point.y, point.z].map(f64::to_bits),
                [12.0, 26.0, 30.0].map(f64::to_bits)
            );
            assert!(source.geometry(1).is_none());
        }
        Ok(())
    }

    #[test]
    fn enhanced_borrowed_source_uses_exact_requested_frame_and_all_group_levels()
    -> Result<(), Box<dyn std::error::Error>> {
        let bytes = fixture("1.2.840.10008.1.2.1", true)?;
        let indexed = Envelope::read(&bytes)?
            .index_source(32_768)
            .map_err(|_| "source index refused")?;
        let mut source = SourceGeometry::new(&indexed).ok_or("enhanced source identity")?;
        assert_eq!(source.identity(), [ENHANCED_CT, INSTANCE, FOR_UID]);
        let parsed = parse_part10(&bytes)?;
        let metadata = project_metadata(&parsed)?;
        let conventional = MultiframeMetadata::new(&metadata)?;
        for requested in [1, 2] {
            let borrowed = source
                .geometry(requested)
                .ok_or("requested enhanced frame")?;
            assert_eq!(borrowed, FrameGeometry::derive(&conventional, requested)?);
            assert_eq!(borrowed.slice_thickness_mm(), Some(4.0));
            assert_eq!(borrowed.spacing_between_slices_mm(), Some(5.0));
            if requested == 2 {
                // PS3.3 C.7.6.16.1.1 selects per-frame IPP and IOP,
                // shared spacing, and the legacy top-level spacing-between.
                // From (10,20,34), +2 along +Y and +6 along -X give (4,22,34).
                let point = borrowed
                    .index_to_world()
                    .apply(Pt::<Index>::new(4.0, 3.0, 0.0));
                assert_eq!(
                    [point.x, point.y, point.z].map(f64::to_bits),
                    [4.0, 22.0, 34.0].map(f64::to_bits)
                );
            }
        }
        assert!(source.geometry(3).is_none());
        Ok(())
    }

    fn fixture(syntax: &str, enhanced: bool) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let class = if enhanced { ENHANCED_CT } else { CT };
        let mut object = InMemDicomObject::new_empty();
        for (tag, text) in [
            (SOP_CLASS, class),
            (SOP_INSTANCE, INSTANCE),
            (FRAME_OF_REFERENCE, FOR_UID),
        ] {
            value(&mut object, tag, VR::UI, text);
        }
        for (tag, scalar) in [
            (ROWS, 4_u16),
            (COLUMNS, 5_u16),
            (Tag(0x0028, 0x0002), 1),
            (Tag(0x0028, 0x0100), 16),
            (Tag(0x0028, 0x0101), 16),
            (Tag(0x0028, 0x0102), 15),
            (Tag(0x0028, 0x0103), 0),
        ] {
            value(&mut object, tag, VR::US, scalar);
        }
        value(&mut object, Tag(0x0028, 0x0004), VR::CS, "MONOCHROME2");
        for (tag, text) in [
            (IMAGE_POSITION, "10\\20\\30"),
            (IMAGE_ORIENTATION, "1\\0\\0\\0\\1\\0"),
            (PIXEL_SPACING, "2\\.5"),
            (IMAGER_PIXEL_SPACING, "3\\.5"),
            (SPACING_BETWEEN_SLICES, "5"),
        ] {
            value(&mut object, tag, VR::DS, text);
        }
        if enhanced {
            value(&mut object, NUMBER_OF_FRAMES, VR::IS, "3");
            let mut measures = InMemDicomObject::new_empty();
            value(&mut measures, PIXEL_SPACING, VR::DS, "2\\.5");
            value(&mut measures, SLICE_THICKNESS, VR::DS, "4");
            let mut shared = InMemDicomObject::new_empty();
            sequence(&mut shared, PIXEL_MEASURES, vec![measures]);
            one_group(
                &mut shared,
                PLANE_ORIENTATION,
                IMAGE_ORIENTATION,
                "1\\0\\0\\0\\1\\0",
            );
            sequence(&mut object, SHARED_GROUPS, vec![shared]);

            let frames = ["10\\20\\30", "10\\20\\32", "10\\20\\34"]
                .into_iter()
                .map(|position| {
                    let mut frame = InMemDicomObject::new_empty();
                    one_group(&mut frame, PLANE_POSITION, IMAGE_POSITION, position);
                    if position == "10\\20\\34" {
                        one_group(
                            &mut frame,
                            PLANE_ORIENTATION,
                            IMAGE_ORIENTATION,
                            "0\\1\\0\\-1\\0\\0",
                        );
                    }
                    frame
                })
                .collect::<Vec<_>>();
            sequence(&mut object, PER_FRAME_GROUPS, frames);
        }
        let pixels = vec![0_u16; if enhanced { 60 } else { 20 }];
        value(
            &mut object,
            Tag(0x7fe0, 0x0010),
            VR::OW,
            PrimitiveValue::U16(pixels.into()),
        );
        let file = object.with_meta(
            FileMetaTableBuilder::new()
                .transfer_syntax(syntax)
                .media_storage_sop_class_uid(class)
                .media_storage_sop_instance_uid(INSTANCE),
        )?;
        let mut bytes = Vec::new();
        file.write_all(&mut bytes)?;
        Ok(bytes)
    }

    fn value(object: &mut InMemDicomObject, tag: Tag, vr: VR, value: impl Into<PrimitiveValue>) {
        object.put(DataElement::new(tag, vr, value.into()));
    }

    fn one_group(object: &mut InMemDicomObject, group: Tag, tag: Tag, text: &str) {
        let mut item = InMemDicomObject::new_empty();
        value(&mut item, tag, VR::DS, text);
        sequence(object, group, vec![item]);
    }

    fn sequence(object: &mut InMemDicomObject, tag: Tag, items: Vec<InMemDicomObject>) {
        object.put(DataElement::new(
            tag,
            VR::SQ,
            DicomValue::new_sequence(items, Length::UNDEFINED),
        ));
    }
}
