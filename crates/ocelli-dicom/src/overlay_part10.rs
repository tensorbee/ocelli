//! Bounded viewer normalization of overlay Part 10 objects.

use crate::{
    BinarySeg, BinarySegError, ExpectedInstanceIdentity, ParseError, RtStructureSet,
    RtStructureSetError, SourceGeometry, SurfaceSegError, SurfaceSegmentation, Tag, VR,
    dicomweb::{
        TAG_SERIES_INSTANCE_UID, TAG_SOP_INSTANCE_UID, TAG_STUDY_INSTANCE_UID,
        validated_instance_uid_text,
    },
    is_rt_structure_set_storage, is_surface_segmentation_storage,
    parse::overlay,
    rt_structure_set::read_rt_overlay,
    segmentation::read_binary_seg_indexed,
    surface_segmentation::read_surface_overlay,
};

/// Borrowed overlay or image-source evidence. The caller owns the encoded bytes.
pub struct OverlayPart10<'a> {
    #[cfg(not(target_arch = "wasm32"))]
    bytes: &'a [u8],
    envelope: overlay::Envelope<'a>,
}

/// The admitted overlay model after its input index has retired.
#[derive(Debug, PartialEq)]
pub enum NormalizedOverlay {
    Binary(BinarySeg),
    RtStructureSet(RtStructureSet),
    Surface(SurfaceSegmentation),
}

/// The Part 10 and workspace refusals shared before normalization.
#[derive(Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum OverlayPart10Error {
    #[error("could not read the overlay Part 10 object")]
    Part10(#[from] ParseError),
    #[error("the overlay exceeds the available parser workspace")]
    Budget,
    #[error("could not reserve overlay parser workspace")]
    Allocation,
    #[error("the overlay source does not have a usable image identity or frame set")]
    SourceIdentity,
    #[error("the overlay instance identity does not match the requested object")]
    RequestedIdentity,
    #[error(transparent)]
    Binary(#[from] BinarySegError),
    #[error(transparent)]
    Surface(#[from] SurfaceSegError),
    #[error(transparent)]
    RtStructureSet(#[from] RtStructureSetError),
}

impl<'a> OverlayPart10<'a> {
    /// Inspect the media SOP class without parsing the data set.
    ///
    /// # Errors
    ///
    /// Refuses unreadable Part 10 File Meta Information.
    pub fn new(bytes: &'a [u8]) -> Result<Self, ParseError> {
        Ok(Self {
            #[cfg(not(target_arch = "wasm32"))]
            bytes,
            envelope: overlay::Envelope::read(bytes)?,
        })
    }

    /// Borrow the complete Part 10 payload selected from its response.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub const fn encoded_bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Visit the exact source frames while their Part 10 index is live.
    ///
    /// The caller charges the encoded input capacity. The visitor receives
    /// the remaining workspace for copying any retained frame records.
    ///
    /// # Errors
    ///
    /// Refuses unusable source metadata or insufficient parser workspace.
    pub fn with_source<T>(
        self,
        available: usize,
        visit: impl FnOnce(SourceGeometry<'_>, usize) -> T,
    ) -> Result<T, OverlayPart10Error> {
        let part10 = self.envelope.index_source(available).map_err(index_error)?;
        let remaining = available
            .checked_sub(part10.retained_bytes())
            .ok_or(OverlayPart10Error::Budget)?;
        let source = SourceGeometry::new(&part10).ok_or(OverlayPart10Error::SourceIdentity)?;
        Ok(visit(source, remaining))
    }

    #[cfg(test)]
    pub(crate) fn borrowed_input_address(&self) -> *const u8 {
        self.envelope.borrowed_dataset_address()
    }

    pub(crate) const fn transfer_syntax_uid(&self) -> &'static str {
        self.envelope.transfer_syntax().uid()
    }

    /// Whether this media SOP class takes the contour or mesh path.
    #[must_use]
    pub fn is_contour(&self) -> bool {
        let class = self.envelope.sop_class_uid();
        is_surface_segmentation_storage(class) || is_rt_structure_set_storage(class)
    }

    /// Read the overlay model within the workspace the caller provides.
    ///
    /// The caller charges the encoded input capacity. The index and model
    /// share `available`.
    ///
    /// # Errors
    ///
    /// Refuses unavailable syntax, unusable overlay data or insufficient
    /// workspace.
    pub fn read_overlay(self, available: usize) -> Result<NormalizedOverlay, OverlayPart10Error> {
        self.read_overlay_checked(available, None)
    }

    /// Validate the requested WADO Study, Series and SOP Instance and normalize
    /// the same indexed object. File Meta class and instance must agree with
    /// the selected dataset. The input stays borrowed under the caller's charge.
    ///
    /// # Errors
    /// Refuses a nonmatching requested identity or an unusable overlay.
    pub fn read_overlay_for_request(
        self,
        available: usize,
        expected: &ExpectedInstanceIdentity,
    ) -> Result<NormalizedOverlay, OverlayPart10Error> {
        self.read_overlay_checked(available, Some(expected))
    }

    fn read_overlay_checked(
        self,
        available: usize,
        expected: Option<&ExpectedInstanceIdentity>,
    ) -> Result<NormalizedOverlay, OverlayPart10Error> {
        let class = self.envelope.sop_class_uid();
        let part10 = self.envelope.index(available).map_err(|error| {
            if error == overlay::IndexError::Part10(ParseError::UnsupportedDataSetTransferSyntax) {
                if is_surface_segmentation_storage(class) {
                    return SurfaceSegError::TransferSyntax.into();
                }
                if is_rt_structure_set_storage(class) {
                    return RtStructureSetError::TransferSyntax.into();
                }
            }
            index_error(error)
        })?;
        let remaining = available
            .checked_sub(part10.retained_bytes())
            .ok_or(OverlayPart10Error::Budget)?;
        if let Some(expected) = expected {
            verify_requested_overlay(&part10, expected)?;
        }
        if is_surface_segmentation_storage(class) {
            Ok(NormalizedOverlay::Surface(read_surface_overlay(
                &part10, remaining,
            )?))
        } else if is_rt_structure_set_storage(class) {
            Ok(NormalizedOverlay::RtStructureSet(read_rt_overlay(
                &part10, remaining,
            )?))
        } else {
            Ok(NormalizedOverlay::Binary(read_binary_seg_indexed(
                &part10, available,
            )?))
        }
    }
}

fn verify_requested_overlay(
    part10: &overlay::Part10<'_>,
    expected: &ExpectedInstanceIdentity,
) -> Result<(), OverlayPart10Error> {
    let dataset = part10.data_set();
    let envelope = part10.envelope();
    for (tag, wanted) in [
        (TAG_STUDY_INSTANCE_UID, expected.study_uid.as_str()),
        (TAG_SERIES_INSTANCE_UID, expected.series_uid.as_str()),
        (TAG_SOP_INSTANCE_UID, expected.instance_uid.as_str()),
        (Tag(0x0008, 0x0016), envelope.sop_class_uid()),
    ] {
        let element = dataset
            .get_unique(tag)
            .ok_or(OverlayPart10Error::RequestedIdentity)?;
        let value = element
            .value()
            .filter(|_| element.vr() == VR::UI)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .and_then(|text| validated_instance_uid_text(text).ok())
            .ok_or(OverlayPart10Error::RequestedIdentity)?;
        if value != wanted {
            return Err(OverlayPart10Error::RequestedIdentity);
        }
    }
    if envelope.sop_instance_uid() != expected.instance_uid {
        return Err(OverlayPart10Error::RequestedIdentity);
    }
    Ok(())
}

fn index_error(error: overlay::IndexError) -> OverlayPart10Error {
    match error {
        overlay::IndexError::Part10(error) => OverlayPart10Error::Part10(error),
        overlay::IndexError::Budget => OverlayPart10Error::Budget,
        overlay::IndexError::Allocation => OverlayPart10Error::Allocation,
    }
}
