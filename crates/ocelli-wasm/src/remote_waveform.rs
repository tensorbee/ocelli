//! Native waveform preparation for the private staged decode route.
//!
//! The retained owner contains only the completed WFM1 bytes and the proven
//! identity. Parsing, calibration and framing remain shared DICOM providers.
use std::num::NonZeroU32;

use ocelli_dicom::{
    DefaultDicomObject, ExpectedInstanceIdentity, Tag, is_waveform_storage, read_waveform,
    write_waveform_record,
};

use crate::remote::{MAX_STAGED_BYTES, RemoteError};

pub(crate) struct StagedWaveform {
    pub(crate) record: Vec<u8>,
    pub(crate) expected: ExpectedInstanceIdentity,
}

pub(crate) fn is_waveform(object: &DefaultDicomObject) -> bool {
    object
        .get(Tag(0x0008, 0x0016))
        .and_then(|element| element.value().to_str().ok())
        .is_some_and(|uid| is_waveform_storage(uid.strip_suffix('\0').unwrap_or(&uid)))
}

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

impl StagedWaveform {
    pub(crate) fn len_for(
        &self,
        study: &str,
        series: &str,
        instance: &str,
    ) -> Result<u32, RemoteError> {
        if self.expected.study_uid != study
            || self.expected.series_uid != series
            || self.expected.instance_uid != instance
        {
            return Err(RemoteError::WrongUid);
        }
        u32::try_from(self.record.len()).map_err(|_| RemoteError::Waveform("waveform-too-large"))
    }

    pub(crate) fn address(&self) -> u32 {
        #[cfg(target_arch = "wasm32")]
        {
            u32::try_from(self.record.as_ptr().addr()).unwrap_or(0)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // Opaque native test address. Tests borrow record(), never
            // dereference this token or allocate a second wire copy.
            u32::from(!self.record.is_empty())
        }
    }
}

#[cfg(test)]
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
