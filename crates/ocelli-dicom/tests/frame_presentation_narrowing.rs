//! Independent Decimal String narrowing controls for the shared resolver.
//! PS3.5 6.2 supplies the finite decimal input. Rust Reference
//! expr.as.numeric.float-narrowing specifies nearest, ties-to-even, and
//! signed infinity on overflow. These literal bit expectations are derived
//! from adjacent binary32 values, not a call to the old helper or a cast.
use dicom_core::{PrimitiveValue, VR};
use ocelli_dicom::{
    FramePresentationError, MetadataElement, MetadataSet, MultiframeMetadata, Tag, decimal_slots,
    resolved_decimals,
};
const FRAME_VOI: Tag = Tag(0x0028, 0x9132);
const CENTER: Tag = Tag(0x0028, 0x1050);

fn metadata(value: &str) -> MetadataSet {
    let mut set = MetadataSet::new();
    assert!(
        set.insert(
            Tag(0x0028, 0x0008),
            MetadataElement::from_primitive(VR::IS, &PrimitiveValue::Str("1".to_owned()),)
        )
        .is_ok()
    );
    assert!(
        set.insert(
            CENTER,
            MetadataElement::from_primitive(VR::DS, &PrimitiveValue::Str(value.to_owned()),)
        )
        .is_ok()
    );
    set
}

#[test]
fn decimal_narrowing_keeps_ties_subnormal_signs_and_finite_endpoints() {
    // At 2^24 binary32 spacing is two. 2^24+1 ties to the lower even
    // significand. 2^24+3 ties to the upper even significand.
    let cases = [
        ("16777217", 0x4b80_0000),
        ("16777219", 0x4b80_0002),
        ("-16777217", 0xcb80_0000),
        ("0", 0),
        ("-0", 0x8000_0000),
        ("1E-46", 0),
        ("-1E-46", 0x8000_0000),
        ("1E-45", 1),
        ("-1E-45", 0x8000_0001),
        ("3.402823466E38", 0x7f7f_ffff),
    ];
    for (text, expected) in cases {
        let set = metadata(text);
        let multi = MultiframeMetadata::new(&set)
            .unwrap_or_else(|e| unreachable!("synthetic fixture: {e:?}"));
        let compact = resolved_decimals(&multi, 0, FRAME_VOI, CENTER)
            .map(|v| v.into_iter().map(f32::to_bits).collect::<Vec<_>>());
        assert_eq!(compact, Ok(vec![expected]), "compact decimal {text}");
        let slots = decimal_slots(&multi, 0, FRAME_VOI, CENTER).map(|v| {
            v.into_iter()
                .map(|x| x.map(f32::to_bits))
                .collect::<Vec<_>>()
        });
        assert_eq!(slots, Ok(vec![Some(expected)]), "paired decimal {text}");
    }
}

#[test]
fn finite_f64_decimal_can_overflow_f32_and_must_be_refused() {
    // These are finite, valid-length DS values. Finiteness of f64 is not
    // sufficient for the f32 consumer, so the post-narrowing check matters.
    for text in ["3.402823568E38", "3.5E38", "-3.5E38"] {
        let set = metadata(text);
        let multi = MultiframeMetadata::new(&set)
            .unwrap_or_else(|e| unreachable!("synthetic fixture: {e:?}"));
        assert_eq!(
            resolved_decimals(&multi, 0, FRAME_VOI, CENTER),
            Err(FramePresentationError::Attribute),
            "compact decimal {text}"
        );
        assert_eq!(
            decimal_slots(&multi, 0, FRAME_VOI, CENTER),
            Err(FramePresentationError::Attribute),
            "paired decimal {text}"
        );
    }
}
