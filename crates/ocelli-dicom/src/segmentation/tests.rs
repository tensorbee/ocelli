use dicom_core::{DataElement, DicomValue, Length, PrimitiveValue};
use dicom_object::{FileMetaTableBuilder, InMemDicomObject};

use super::*;
use crate::parse_part10;

fn put(item: &mut InMemDicomObject, tag: Tag, vr: VR, value: impl Into<PrimitiveValue>) {
    item.put(DataElement::new(tag, vr, value.into()));
}

fn sq(item: &mut InMemDicomObject, tag: Tag, items: Vec<InMemDicomObject>) {
    item.put(DataElement::new(
        tag,
        VR::SQ,
        DicomValue::new_sequence(items, Length::UNDEFINED),
    ));
}

fn frame(z: &str, number: u16, raw_source_number: &str) -> InMemDicomObject {
    let mut item = InMemDicomObject::new_empty();
    let mut position = InMemDicomObject::new_empty();
    put(&mut position, IMAGE_POSITION, VR::DS, z);
    sq(&mut item, PLANE_POSITION, vec![position]);

    let mut identification = InMemDicomObject::new_empty();
    put(&mut identification, REFERENCED_SEGMENT, VR::US, number);
    sq(&mut item, SEGMENT_IDENTIFICATION, vec![identification]);

    let mut source = InMemDicomObject::new_empty();
    put(
        &mut source,
        REFERENCED_SOP_CLASS,
        VR::UI,
        "1.2.840.10008.5.1.4.1.1.2",
    );
    put(&mut source, REFERENCED_SOP_INSTANCE, VR::UI, "2.25.2513");
    put(&mut source, REFERENCED_FRAMES, VR::IS, raw_source_number);
    let mut derivation = InMemDicomObject::new_empty();
    sq(&mut derivation, SOURCE_IMAGE, vec![source]);
    sq(&mut item, DERIVATION_IMAGE, vec![derivation]);
    item
}

fn bytes(
    syntax: &str,
    charset: Option<&str>,
    label: &str,
    word_carrier: bool,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut object = InMemDicomObject::new_empty();
    if let Some(charset) = charset {
        put(&mut object, SPECIFIC_CHARACTER_SET, VR::CS, charset);
    }
    put(&mut object, SOP_CLASS, VR::UI, SEG_STORAGE);
    put(&mut object, SOP_INSTANCE, VR::UI, "2.25.2511");
    put(&mut object, Tag(0x0020, 0x000d), VR::UI, "2.25.2514");
    put(&mut object, Tag(0x0020, 0x000e), VR::UI, "2.25.2515");
    put(&mut object, FRAME_OF_REFERENCE, VR::UI, "2.25.2512");
    put(&mut object, SEGMENTATION_TYPE, VR::CS, "BINARY");
    put(&mut object, Tag(0x0028, 4), VR::CS, "MONOCHROME2");
    put(&mut object, NUMBER_OF_FRAMES, VR::IS, "2");
    for (tag, value) in [
        (ROWS, 1_u16),
        (COLUMNS, 3),
        (Tag(0x0028, 2), 1),
        (Tag(0x0028, 0x0100), 1),
        (Tag(0x0028, 0x0101), 1),
        (Tag(0x0028, 0x0102), 0),
        (Tag(0x0028, 0x0103), 0),
    ] {
        put(&mut object, tag, VR::US, value);
    }
    if word_carrier {
        put(&mut object, PIXEL_DATA, VR::OW, 0x15_u16);
    } else {
        put(
            &mut object,
            PIXEL_DATA,
            VR::OB,
            PrimitiveValue::U8(vec![0x15, 0].into()),
        );
    }
    let mut first = InMemDicomObject::new_empty();
    put(&mut first, SEGMENT_NUMBER, VR::US, 1_u16);
    put(&mut first, SEGMENT_LABEL, VR::LO, label);
    put(
        &mut first,
        RECOMMENDED_CIELAB,
        VR::US,
        PrimitiveValue::U16(vec![65535, 32768, 32768].into()),
    );
    let mut second = InMemDicomObject::new_empty();
    put(&mut second, SEGMENT_NUMBER, VR::US, 2_u16);
    put(&mut second, SEGMENT_LABEL, VR::LO, "Second");
    sq(&mut object, SEGMENT_SEQUENCE, vec![first, second]);

    let mut measures = InMemDicomObject::new_empty();
    put(&mut measures, PIXEL_SPACING, VR::DS, "0.8\\1.6");
    put(&mut measures, SLICE_THICKNESS, VR::DS, "2.5");
    let mut orientation = InMemDicomObject::new_empty();
    put(
        &mut orientation,
        IMAGE_ORIENTATION,
        VR::DS,
        "1\\0\\0\\0\\1\\0",
    );
    let mut shared = InMemDicomObject::new_empty();
    sq(&mut shared, PLANE_ORIENTATION, vec![orientation]);
    sq(&mut shared, PIXEL_MEASURES, vec![measures]);
    sq(&mut object, SHARED_GROUPS, vec![shared]);
    sq(
        &mut object,
        PER_FRAME_GROUPS,
        vec![frame("1\\2\\3", 1, "1"), frame("1\\2\\5", 2, "2")],
    );

    let file = object.with_meta(
        FileMetaTableBuilder::new()
            .transfer_syntax(syntax)
            .media_storage_sop_class_uid(SEG_STORAGE)
            .media_storage_sop_instance_uid("2.25.2511"),
    )?;
    let mut bytes = Vec::new();
    file.write_all(&mut bytes)?;
    Ok(bytes)
}

#[test]
fn indexed_binary_seg_matches_the_owning_reader_in_every_native_syntax()
-> Result<(), Box<dyn std::error::Error>> {
    for (syntax, words) in [
        ("1.2.840.10008.1.2", true),
        ("1.2.840.10008.1.2.1", false),
        ("1.2.840.10008.1.2.1", true),
        ("1.2.840.10008.1.2.2", true),
    ] {
        let bytes = bytes(syntax, Some("ISO_IR 100"), "Café", words)?;
        let owned = read_binary_seg(&parse_part10(&bytes)?, 8192)?;
        let index = overlay::Envelope::read(&bytes)?
            .index(8192)
            .map_err(|error| format!("{error:?}"))?;
        let candidate = read_binary_seg_indexed(&index, 8192)?;
        assert_eq!(candidate, owned);
        let [first, second] = candidate.frames.as_slice() else {
            return Err("two frames".into());
        };
        assert_eq!(first.labels, [1, 0, 1]);
        assert_eq!(second.labels, [0, 2, 0]);
        let [first, _] = candidate.segments.as_slice() else {
            return Err("two segments".into());
        };
        assert_eq!(first.label, "Café");
    }
    Ok(())
}

#[test]
fn indexed_binary_seg_keeps_all_pinned_label_charsets_in_accounted_workspace()
-> Result<(), Box<dyn std::error::Error>> {
    for (charset, label) in [
        (None, "Default"),
        (Some("ISO_IR 100"), "Café"),
        (Some("ISO_IR 192"), "Café 检"),
        (Some("ISO_IR 13"), "ｾｸﾞ"),
        (Some("ISO 2022 IR 87"), "輪郭A"),
        (Some("ISO_IR 101"), "Łódź"),
        (Some("ISO_IR 109"), "Ħaġar"),
        (Some("ISO_IR 110"), "Ārsts"),
        (Some("ISO_IR 126"), "Εικόνα"),
        (Some("ISO_IR 127"), "صورة"),
        (Some("ISO_IR 138"), "דגימה"),
        (Some("ISO_IR 144"), "Контур"),
        (Some("ISO_IR 149"), "영상"),
        (Some("ISO_IR 166"), "ภาพ"),
        (Some("GB18030"), "结构𠀀"),
        (Some("GBK"), "结构"),
    ] {
        let bytes = bytes("1.2.840.10008.1.2.1", charset, label, false)?;
        let owned = read_binary_seg(&parse_part10(&bytes)?, 8192)?;
        let index = overlay::Envelope::read(&bytes)?
            .index(8192)
            .map_err(|error| format!("{error:?}"))?;
        let mut low = 0;
        let mut high = 8192;
        assert_eq!(read_binary_seg_indexed(&index, high)?, owned);
        while low + 1 < high {
            let middle = (low + high) / 2;
            match read_binary_seg_indexed(&index, middle) {
                Ok(_) => high = middle,
                Err(BinarySegError::Budget) => low = middle,
                Err(error) => return Err(error.into()),
            }
        }
        let exact = read_binary_seg_indexed(&index, high)?;
        assert_eq!(exact, owned);
        assert_eq!(
            exact.segments.first().map(|segment| segment.label.as_str()),
            Some(label)
        );
        assert!(matches!(
            read_binary_seg_indexed(&index, high - 1),
            Err(BinarySegError::Budget)
        ));
    }
    Ok(())
}

#[test]
fn selected_wado_overlay_reuses_the_input_range_and_normalizes_the_exact_requested_seg()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::{DicomwebSource, ExpectedInstanceIdentity, OverlayPart10, OverlayPart10Error};

    let syntax = "1.2.840.10008.1.2.1";
    let data = bytes(syntax, None, "synthetic overlay", false)?;
    let mut multipart = format!(
        "--overlay-part\r\nContent-Type: application/dicom; transfer-syntax=\"{syntax}\"\r\nContent-Location: /instances/2.25.2511\r\nContent-Length: {}\r\n\r\n",
        data.len()
    )
    .into_bytes();
    let offset = multipart.len();
    multipart.extend_from_slice(&data);
    multipart.extend_from_slice(b"\r\n--overlay-part--\r\n");
    assert!(matches!(
        DicomwebSource.overlay_part10(&multipart, "overlay-part", multipart.len(), 64),
        Err(crate::RemoteOverlayEnvelopeError::Framing(
            crate::SourceError::SizeLimit
        ))
    ));
    let local = OverlayPart10::new(&data)?.read_overlay(8192)?;
    let remote =
        DicomwebSource.overlay_part10(&multipart, "overlay-part", multipart.len(), 64 * 1024)?;
    let selected = multipart
        .get(offset..offset + data.len())
        .ok_or("fixture range missing")?;
    let envelope = overlay::Envelope::read(selected)?;
    assert_eq!(
        remote.borrowed_input_address(),
        envelope.borrowed_dataset_address()
    );
    let expected = ExpectedInstanceIdentity::try_new("2.25.2514", "2.25.2515", "2.25.2511")?;
    assert_eq!(remote.read_overlay_for_request(8192, &expected)?, local);
    for (study, series, sop) in [
        ("2.25.2519", "2.25.2515", "2.25.2511"),
        ("2.25.2514", "2.25.2519", "2.25.2511"),
        ("2.25.2514", "2.25.2515", "2.25.2519"),
    ] {
        let expected = ExpectedInstanceIdentity::try_new(study, series, sop)?;
        let remote = DicomwebSource.overlay_part10(
            &multipart,
            "overlay-part",
            multipart.len(),
            64 * 1024,
        )?;
        assert_eq!(
            remote.read_overlay_for_request(8192, &expected),
            Err(OverlayPart10Error::RequestedIdentity)
        );
    }
    Ok(())
}
