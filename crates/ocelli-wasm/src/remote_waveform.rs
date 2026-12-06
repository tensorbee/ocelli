//! Native waveform preparation for the private staged decode route.
//!
//! The retained owner contains only the completed WFM1 bytes and the proven
//! identity. Parsing, calibration and framing remain shared DICOM providers.
#[cfg(not(target_arch = "wasm32"))]
use std::num::NonZeroU32;

#[cfg(target_arch = "wasm32")]
use ocelli_dicom::ParsedDicom;
use ocelli_dicom::{DefaultDicomObject, ExpectedInstanceIdentity, Tag, is_waveform_storage};
#[cfg(not(target_arch = "wasm32"))]
use ocelli_dicom::{read_waveform, write_waveform_record};

#[cfg(not(target_arch = "wasm32"))]
use crate::remote::{MAX_STAGED_BYTES, RemoteError, matches_staged_identity};

pub(crate) struct StagedWaveform {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) record: Vec<u8>,
    #[cfg(target_arch = "wasm32")]
    pub(crate) parsed: Option<Box<ParsedDicom>>,
    pub(crate) expected: ExpectedInstanceIdentity,
}

pub(crate) fn is_waveform(object: &DefaultDicomObject) -> bool {
    object
        .get(Tag(0x0008, 0x0016))
        .and_then(|element| element.value().to_str().ok())
        .is_some_and(|uid| is_waveform_storage(uid.strip_suffix('\0').unwrap_or(&uid)))
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn prepare(
    object: &DefaultDicomObject,
    expected: ExpectedInstanceIdentity,
    parse_count: u32,
) -> Result<StagedWaveform, RemoteError> {
    let waveform = read_waveform(object).map_err(|error| RemoteError::Waveform(error.code()))?;
    let count = NonZeroU32::new(parse_count).ok_or(RemoteError::Waveform("waveform-record"))?;
    let record = write_waveform_record(&waveform, Some(count))
        .map_err(|error| RemoteError::Waveform(error.code()))?;
    let limit = usize::try_from(MAX_STAGED_BYTES).map_err(|_| RemoteError::TooLarge)?;
    if record.len() > limit || record.capacity() > limit {
        return Err(RemoteError::Waveform("waveform-too-large"));
    }
    // The calibrated vector dies here, before the caller commits this owner.
    Ok(StagedWaveform { record, expected })
}

#[cfg(not(target_arch = "wasm32"))]
impl StagedWaveform {
    pub(crate) fn len_for(
        &self,
        study: &str,
        series: &str,
        instance: &str,
    ) -> Result<u32, RemoteError> {
        if !matches_staged_identity(&self.expected, study, series, instance) {
            return Err(RemoteError::WrongUid);
        }
        u32::try_from(self.record.len()).map_err(|_| RemoteError::Waveform("waveform-too-large"))
    }

    pub(crate) fn address(&self) -> u32 {
        // Opaque native test address. Tests borrow record(), never
        // dereference this token or allocate a second wire copy.
        u32::from(!self.record.is_empty())
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn retained_waveform_has_only_the_wire_and_proven_identity_owners() {
        // The source-kind discriminant lives in StagedSource, not in another
        // parse/metadata/sample/body owner hidden beside these two fields.
        assert_eq!(
            core::mem::size_of::<StagedWaveform>(),
            core::mem::size_of::<Vec<u8>>() + core::mem::size_of::<ExpectedInstanceIdentity>()
        );
    }
}
