//! Optional source metadata for the browser's prompted mask export.

use ocelli_dicom::{
    FrameGeometry, MetadataSet, MultiframeMetadata, ParsedDicom, SourceExportMetadata, Tag, VR,
    is_valid_uid,
};

pub(super) struct FixedString<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> FixedString<N> {
    fn new(text: &str) -> Option<Self> {
        let mut bytes = [0; N];
        bytes
            .get_mut(..text.len())?
            .copy_from_slice(text.as_bytes());
        Some(Self {
            bytes,
            len: text.len(),
        })
    }

    pub(super) fn text(&self) -> &str {
        self.bytes
            .get(..self.len)
            .and_then(|value| str::from_utf8(value).ok())
            .unwrap_or_default()
    }
}

pub(super) struct ExportSource {
    pub(super) study: FixedString<64>,
    pub(super) series: FixedString<64>,
    pub(super) class: FixedString<64>,
    pub(super) instance: FixedString<64>,
    pub(super) geometry: FrameGeometry,
    pub(super) explicit_frame: bool,
    pub(super) lossy: bool,
    pub(super) ratio: Option<FixedString<128>>,
    pub(super) method: Option<FixedString<128>>,
}

impl ExportSource {
    pub(super) fn read(
        parsed: &ParsedDicom,
        metadata: &MetadataSet,
        frame: usize,
        frames: usize,
    ) -> Option<Self> {
        if frame != 0 || frames != 1 {
            return None;
        }
        let object = parsed.object();
        let uid = |tag| {
            let element = object.get(tag)?;
            if element.vr() != VR::UI {
                return None;
            }
            let text = element.to_str().ok()?;
            let text = text.trim_end_matches([' ', '\0']);
            is_valid_uid(text).then(|| FixedString::new(text)).flatten()
        };
        let text = |tag, vr| {
            let Some(element) = object.get(tag) else {
                return Some(None);
            };
            if element.vr() != vr {
                return None;
            }
            let value = element.to_str().ok()?;
            let value = value.trim();
            (!value.is_empty())
                .then(|| FixedString::<128>::new(value).map(Some))
                .flatten()
        };
        let flag = text(Tag(0x0028, 0x2110), VR::CS)?;
        let lossy = SourceExportMetadata::loss_flag(
            parsed.transfer_syntax().uid(),
            flag.as_ref().map(FixedString::text),
        )?;
        let class = uid(Tag(0x0008, 0x0016))?;
        let instance = uid(Tag(0x0008, 0x0018))?;
        if class.text() != object.meta().media_storage_sop_class_uid()
            || instance.text() != object.meta().media_storage_sop_instance_uid()
        {
            return None;
        }
        Some(Self {
            study: uid(Tag(0x0020, 0x000d))?,
            series: uid(Tag(0x0020, 0x000e))?,
            class,
            instance,
            geometry: FrameGeometry::derive(&MultiframeMetadata::new(metadata).ok()?, frame)
                .ok()?,
            explicit_frame: object.get(Tag(0x0028, 0x0008)).is_some(),
            lossy,
            ratio: text(Tag(0x0028, 0x2112), VR::DS)?,
            method: text(Tag(0x0028, 0x2114), VR::CS)?,
        })
    }
}

pub(super) fn prompt_source_bytes(sources: &Vec<ExportSource>) -> u64 {
    u64::try_from(sources.capacity().saturating_mul(size_of::<ExportSource>())).unwrap_or(u64::MAX)
}

pub(super) fn prompt_source_storage(count: usize, available: usize) -> Option<Vec<ExportSource>> {
    if count.checked_mul(size_of::<ExportSource>())? > available {
        return None;
    }
    let mut sources = Vec::new();
    sources.try_reserve_exact(count).ok()?;
    (prompt_source_bytes(&sources) <= u64::try_from(available).ok()?).then_some(sources)
}
