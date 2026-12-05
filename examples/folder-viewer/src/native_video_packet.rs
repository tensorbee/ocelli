//! Feed the platform decoder the same access unit in its required framing.
use crate::native_video_session::NativeDecodeError;
use crate::video_source::SOURCE_BYTE_CAP;
use ocelli_codec::video::{SampleFormat, annex_b_nal_units};
use std::borrow::Cow;

pub(crate) fn packet_for_platform(
    sample: &[u8],
    format: SampleFormat,
) -> Result<Cow<'_, [u8]>, NativeDecodeError> {
    if matches!(format, SampleFormat::LengthPrefixed { .. }) {
        return Ok(Cow::Borrowed(sample));
    }
    let mut size = 0_usize;
    for nal in annex_b_nal_units(sample) {
        if nal.is_empty() {
            return Err(NativeDecodeError::Invalid);
        }
        size = size
            .checked_add(4)
            .and_then(|size| size.checked_add(nal.len()))
            .ok_or(NativeDecodeError::Invalid)?;
    }
    if size == 0 || size > SOURCE_BYTE_CAP {
        return Err(NativeDecodeError::Invalid);
    }

    let mut packet = Vec::new();
    packet
        .try_reserve_exact(size)
        .map_err(|_| NativeDecodeError::Busy)?;
    for nal in annex_b_nal_units(sample) {
        // Every NAL fits in the checked source-byte ceiling above.
        let length = u32::try_from(nal.len()).map_err(|_| NativeDecodeError::Invalid)?;
        packet.extend_from_slice(&length.to_be_bytes());
        packet.extend_from_slice(nal);
    }
    Ok(Cow::Owned(packet))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annex_b_uses_a_four_byte_big_endian_count_per_unit() -> Result<(), NativeDecodeError> {
        // Annex B permits the initial zero before the prefix, and the final
        // zeros belong to the byte stream. MP4 stores each NAL's own byte count.
        let annex_b = [0, 0, 0, 1, 0x67, 0x89, 0, 0, 1, 0x68, 0, 0];
        assert_eq!(
            packet_for_platform(&annex_b, SampleFormat::StartCodes)?.as_ref(),
            [0, 0, 0, 2, 0x67, 0x89, 0, 0, 0, 1, 0x68]
        );
        let mp4 = [0, 2, 0x67, 0x89, 0, 1, 0x68];
        let format = SampleFormat::LengthPrefixed { length_size: 2 };
        assert!(matches!(
            packet_for_platform(&mp4, format)?,
            Cow::Borrowed(bytes) if bytes == mp4
        ));
        assert_eq!(
            packet_for_platform(&[0x67], SampleFormat::StartCodes),
            Err(NativeDecodeError::Invalid)
        );
        Ok(())
    }
}
