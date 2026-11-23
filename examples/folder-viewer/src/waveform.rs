//! Native waveform request preparation. No patient values enter refusals.
//!
//! One parse, the shared C.10.9 reader and the shared WFM1 writer. The
//! calibrated vector is borrowed during serialization and then dropped.

use std::sync::{Arc, atomic::AtomicUsize};

use ocelli_dicom::{WaveformError, parse_part10, read_waveform, write_waveform_record};

use crate::held::InflightCharge;

/// Serialized local record and its delivery lifetime charge.
pub(crate) struct WaveformRecord {
    pub(crate) bytes: Vec<u8>,
    pub(crate) charge: InflightCharge,
}

/// Read one synthetic or local Part10 body into a local WFM1 record.
/// The local producer never supplies a decode parse counter.
pub(crate) fn prepare(
    bytes: &[u8],
    inflight: Arc<AtomicUsize>,
) -> Result<WaveformRecord, WaveformError> {
    let parsed = parse_part10(bytes).map_err(|_| WaveformError::Record)?;
    let waveform = read_waveform(parsed.object())?;
    drop(parsed);
    // The reader's calibrated channel-major vector has one bounded f32 per
    // accepted sample. This is logical sample accounting, not measured RSS.
    let sample_charge = InflightCharge::new(
        Arc::clone(&inflight),
        std::mem::size_of_val(waveform.samples()),
    )
    .map_err(|_| WaveformError::Record)?;
    // One ordered owner also covers serializer and output-charge refusals.
    let source = (waveform, sample_charge);
    let record = write_waveform_record(&source.0, None)?;
    let charge =
        InflightCharge::new(inflight, record.capacity()).map_err(|_| WaveformError::Record)?;
    drop(source);
    Ok(WaveformRecord {
        bytes: record,
        charge,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use dicom_core::{DataElement, DicomValue, Length, PrimitiveValue, Tag, VR};
    use dicom_object::{FileMetaTableBuilder, InMemDicomObject};
    use std::sync::atomic::Ordering;
    fn require<T>(result: Result<T, impl std::fmt::Debug>) -> T {
        assert!(result.is_ok(), "synthetic fixture failed");
        let Ok(value) = result else {
            unreachable!("asserted immediately above")
        };
        value
    }
    fn text(object: &mut InMemDicomObject, tag: Tag, vr: VR, value: &str) {
        object.put(DataElement::new(tag, vr, PrimitiveValue::from(value)));
    }
    fn sequence(object: &mut InMemDicomObject, tag: Tag, items: Vec<InMemDicomObject>) {
        object.put(DataElement::new(
            tag,
            VR::SQ,
            DicomValue::new_sequence(items, Length::UNDEFINED),
        ));
    }

    /// The first channel calibrates 1000/-500 to .5/-2.5 mV. The second stays
    /// raw 7/-9 even with calibration present, because status is UNCALIBRATED.
    pub(crate) fn file(label: &str, padding: bool, display_scale: bool) -> Vec<u8> {
        let mut calibrated = InMemDicomObject::new_empty();
        text(&mut calibrated, Tag(0x003a, 0x0203), VR::SH, label);
        calibrated.put(DataElement::new(
            Tag(0x003a, 0x021a),
            VR::US,
            PrimitiveValue::from(16_u16),
        ));
        text(&mut calibrated, Tag(0x003a, 0x0210), VR::DS, "0.001");
        text(&mut calibrated, Tag(0x003a, 0x0212), VR::DS, "2");
        text(&mut calibrated, Tag(0x003a, 0x0213), VR::DS, "-1.5");
        text(&mut calibrated, Tag(0x003a, 0x0215), VR::DS, "2");
        text(&mut calibrated, Tag(0x003a, 0x0218), VR::DS, "0.001");
        let mut unit = InMemDicomObject::new_empty();
        text(&mut unit, Tag(0x0008, 0x0100), VR::SH, "mV");
        sequence(&mut calibrated, Tag(0x003a, 0x0211), vec![unit]);
        let mut raw = calibrated.clone();
        text(&mut raw, Tag(0x003a, 0x0203), VR::SH, "raw");
        text(
            &mut raw,
            Tag(0x003a, 0x0205),
            VR::CS,
            "INVALID\\UNCALIBRATED",
        );
        // Remove the calibrated channel's skew from the raw channel.
        raw.remove_element(Tag(0x003a, 0x0215));
        raw.remove_element(Tag(0x003a, 0x0218));
        let mut group = InMemDicomObject::new_empty();
        group.put(DataElement::new(
            Tag(0x003a, 0x0005),
            VR::US,
            PrimitiveValue::from(2_u16),
        ));
        group.put(DataElement::new(
            Tag(0x003a, 0x0010),
            VR::UL,
            PrimitiveValue::from(2_u32),
        ));
        text(&mut group, Tag(0x003a, 0x001a), VR::DS, "500");
        text(&mut group, Tag(0x003a, 0x0020), VR::SH, "synthetic");
        group.put(DataElement::new(
            Tag(0x5400, 0x1004),
            VR::US,
            PrimitiveValue::from(16_u16),
        ));
        text(&mut group, Tag(0x5400, 0x1006), VR::CS, "SS");
        if padding {
            group.put(DataElement::new(
                Tag(0x5400, 0x100a),
                VR::OW,
                PrimitiveValue::from(7_u16),
            ));
        }
        group.put(DataElement::new(
            Tag(0x5400, 0x1010),
            VR::OW,
            PrimitiveValue::U16(vec![1000, 7, 0xfe0c, 0xfff7].into()),
        ));
        sequence(&mut group, Tag(0x003a, 0x0200), vec![calibrated, raw]);
        let mut object = InMemDicomObject::new_empty();
        text(
            &mut object,
            Tag(0x0008, 0x0016),
            VR::UI,
            "1.2.840.10008.5.1.4.1.1.9.1.2",
        );
        if display_scale {
            object.put(DataElement::new(
                Tag(0x003a, 0x0230),
                VR::FL,
                PrimitiveValue::from(25_f32),
            ));
        }
        sequence(&mut object, Tag(0x5400, 0x0100), vec![group]);
        let file = require(
            object.with_meta(
                FileMetaTableBuilder::new()
                    .transfer_syntax("1.2.840.10008.1.2.1")
                    .media_storage_sop_instance_uid("2.25.1"),
            ),
        );
        let mut bytes = Vec::new();
        require(file.write_all(&mut bytes));
        bytes
    }

    #[test]
    fn local_record_holds_charge_until_delivery_owner_drops() {
        let counter = Arc::new(AtomicUsize::new(0));
        let record = require(prepare(&file("II", false, false), Arc::clone(&counter)));
        assert_eq!(record.bytes.get(..4), Some(b"WFM1".as_slice()));
        let header = record
            .bytes
            .get(4..8)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .map(u32::from_le_bytes)
            .unwrap_or(0);
        let body = 8 + usize::try_from(header).unwrap_or(0);
        assert_eq!(
            record.bytes.get(body..),
            Some([0, 0, 0, 63, 0, 0, 32, 192, 0, 0, 224, 64, 0, 0, 16, 193].as_slice())
        );
        assert_eq!(counter.load(Ordering::Relaxed), record.bytes.capacity());
        drop(record);
        assert_eq!(counter.load(Ordering::Relaxed), 0);
    }
    #[test]
    fn local_record_output_charge_refusal_retires_samples_and_allows_retry() {
        // Four f32 samples consume exactly16 logical accounting bytes.
        // Filling the remaining counter refuses the independently owned output.
        let initial = usize::MAX - 16;
        let counter = Arc::new(AtomicUsize::new(initial));
        let bytes = file("II", false, false);
        let error = prepare(&bytes, Arc::clone(&counter)).err();
        assert_eq!(error.map(|e| e.code()), Some("waveform-record"));
        assert_eq!(counter.load(Ordering::Relaxed), initial);
        counter.store(0, Ordering::Relaxed);
        let record = require(prepare(&bytes, Arc::clone(&counter)));
        drop(record);
        assert_eq!(counter.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn local_record_refuses_structurally_then_accepts_a_valid_retry() {
        let counter = Arc::new(AtomicUsize::new(0));
        let error = prepare(b"not a Part10 file", Arc::clone(&counter)).err();
        assert_eq!(error.map(|e| e.code()), Some("waveform-record"));
        let image = require(crate::slice(0).ok_or("synthetic image absent"));
        let error = prepare(&image, Arc::clone(&counter)).err();
        assert_eq!(error.map(|e| e.code()), Some("waveform-class"));
        assert_eq!(counter.load(Ordering::Relaxed), 0);
        let record = require(prepare(&file("II", false, false), Arc::clone(&counter)));
        drop(record);
        assert_eq!(counter.load(Ordering::Relaxed), 0);
    }
}
