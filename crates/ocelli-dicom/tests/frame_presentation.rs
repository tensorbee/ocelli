//! Synthetic per-frame presentation fixtures for F-202 slice 1.
//!
//! The shared resolvers in `ocelli_dicom::frame_presentation` are exercised
//! against hand-encoded synthetic enhanced metadata. Every expected value is
//! derived from the encoded attributes and the cited PS3.3 section, computed
//! independently of the implementation, never from reading it.
//!
//! Citations: PS3.3 C.7.6.16 (functional-group lookup, per-frame first, then
//! shared, then a permitted top-level fallback), C.7.6.16.2.9 (Pixel Value
//! Transformation Sequence macro), C.7.6.16.2.10 (Frame VOI LUT Sequence
//! macro), C.11.1 (modality value), C.11.2.1.2 (LINEAR window), and
//! C.11.2.1.2.2 (Window Center, Window Width and Window Center and Width
//! Explanation pair by position).

use dicom_core::{PrimitiveValue, VR};
use ocelli_core::{Modality, Stored};
use ocelli_dicom::{
    FramePresentationError, MetadataElement, MetadataSet, MultiframeMetadata, Tag, WindowInput,
    decimal_slots, first_usable_window_index, frame_has_modality_lut_sequence, frame_modality_lut,
    frame_rescale, frame_voi_function, frame_voi_lut, frame_window_slots, group_has, open_frame,
    parse_part10, project_metadata, resolved_decimals, resolved_slots, resolved_text,
};
use ocelli_pixel::{ModalityTransform, VoiFunction, VoiTransform};

const NUMBER_OF_FRAMES: Tag = Tag(0x0028, 0x0008);
const RESCALE_INTERCEPT: Tag = Tag(0x0028, 0x1052);
const RESCALE_SLOPE: Tag = Tag(0x0028, 0x1053);
const WINDOW_CENTER: Tag = Tag(0x0028, 0x1050);
const WINDOW_WIDTH: Tag = Tag(0x0028, 0x1051);
const VOI_FUNCTION: Tag = Tag(0x0028, 0x1056);
const MODALITY_LUT_SEQUENCE: Tag = Tag(0x0028, 0x3000);
const FRAME_VOI_LUT_SEQUENCE: Tag = Tag(0x0028, 0x9132);
const PIXEL_VALUE_TRANSFORMATION: Tag = Tag(0x0028, 0x9145);
const SHARED_FUNCTIONAL_GROUPS: Tag = Tag(0x5200, 0x9229);
const PER_FRAME_FUNCTIONAL_GROUPS: Tag = Tag(0x5200, 0x9230);

fn require<T: std::fmt::Debug>(result: Result<T, impl std::fmt::Debug>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => unreachable!("fixture refused: {error:?}"),
    }
}

/// `f32` compared by bit pattern, the way the crate's own fixtures compare.
fn bits(value: f32) -> u32 {
    value.to_bits()
}

fn insert(set: &mut MetadataSet, tag: Tag, element: MetadataElement) {
    assert!(set.insert(tag, element).is_ok());
}

fn text(vr: VR, value: &str) -> MetadataElement {
    MetadataElement::from_primitive(vr, &PrimitiveValue::Str(value.to_owned()))
}

fn texts(vr: VR, values: &[&str]) -> MetadataElement {
    let values = values
        .iter()
        .map(|value| (*value).to_owned())
        .collect::<Vec<_>>();
    MetadataElement::from_primitive(vr, &PrimitiveValue::Strs(values.into()))
}

/// One functional-group sequence element whose single item holds the named
/// attributes.
fn group_element(attributes: Vec<(Tag, MetadataElement)>) -> MetadataElement {
    let mut item = MetadataSet::new();
    for (tag, element) in attributes {
        insert(&mut item, tag, element);
    }
    MetadataElement::sequence(vec![item])
}

/// One per-frame item carrying the named functional groups.
fn frame_item(groups: Vec<(Tag, MetadataElement)>) -> MetadataSet {
    let mut item = MetadataSet::new();
    for (tag, element) in groups {
        insert(&mut item, tag, element);
    }
    item
}

fn enhanced(frames: Vec<MetadataSet>, shared: Option<Vec<(Tag, MetadataElement)>>) -> MetadataSet {
    let mut metadata = MetadataSet::new();
    insert(
        &mut metadata,
        NUMBER_OF_FRAMES,
        text(VR::IS, &frames.len().to_string()),
    );
    if let Some(shared) = shared {
        insert(
            &mut metadata,
            SHARED_FUNCTIONAL_GROUPS,
            MetadataElement::sequence(vec![frame_item(shared)]),
        );
    }
    insert(
        &mut metadata,
        PER_FRAME_FUNCTIONAL_GROUPS,
        MetadataElement::sequence(frames),
    );
    metadata
}

fn window_group(center: &str, width: &str, function: Option<&str>) -> (Tag, MetadataElement) {
    let mut attributes = vec![
        (WINDOW_CENTER, text(VR::DS, center)),
        (WINDOW_WIDTH, text(VR::DS, width)),
    ];
    if let Some(function) = function {
        attributes.push((VOI_FUNCTION, text(VR::CS, function)));
    }
    (FRAME_VOI_LUT_SEQUENCE, group_element(attributes))
}

fn rescale_group(slope: Option<&str>, intercept: Option<&str>) -> (Tag, MetadataElement) {
    let mut attributes = Vec::new();
    if let Some(slope) = slope {
        attributes.push((RESCALE_SLOPE, text(VR::DS, slope)));
    }
    if let Some(intercept) = intercept {
        attributes.push((RESCALE_INTERCEPT, text(VR::DS, intercept)));
    }
    (PIXEL_VALUE_TRANSFORMATION, group_element(attributes))
}

/// AC32's contradiction instance, at the resolver level.
///
/// PS3.3 C.7.6.16.2.9 and C.7.6.16.2.10. The top level stores Rescale Slope 3
/// and Rescale Intercept 0, which is wrong for both frames. Frame 0 stores
/// 1000 with its own rescale 1 and -1024 and its own LINEAR window 40 and
/// 400, so its modality value is `1000 * 1 + (-1024) = -24` (PS3.3 C.11.1)
/// and its LINEAR display is `((-24 - 39.5) / 399 + 0.5) * 255 = 86.917`,
/// byte 87 (PS3.3 C.11.2.1.2). Frame 1 stores 1000 with its own rescale 2 and
/// 0 and its own LINEAR window 2000 and 400, so its modality value is
/// `1000 * 2 + 0 = 2000` and its display is
/// `((2000 - 1999.5) / 399 + 0.5) * 255 = 127.820`, byte 128. A resolver that
/// reads the top level applies rescale 3 and 0, draws 3000 modality, and
/// 255 on both frames. One that drops per-frame windows draws 255 on
/// frame 1.
fn contradiction_fixture() -> MetadataSet {
    let mut metadata = enhanced(
        vec![
            frame_item(vec![
                rescale_group(Some("1"), Some("-1024")),
                window_group("40", "400", Some("LINEAR")),
            ]),
            frame_item(vec![
                rescale_group(Some("2"), Some("0")),
                window_group("2000", "400", Some("LINEAR")),
            ]),
        ],
        None,
    );
    insert(&mut metadata, RESCALE_SLOPE, text(VR::DS, "3"));
    insert(&mut metadata, RESCALE_INTERCEPT, text(VR::DS, "0"));
    insert(&mut metadata, WINDOW_CENTER, text(VR::DS, "40"));
    insert(&mut metadata, WINDOW_WIDTH, text(VR::DS, "400"));
    insert(&mut metadata, VOI_FUNCTION, text(VR::CS, "SIGMOID"));
    metadata
}

/// PS3.3 C.7.6.16: per-frame answers first, then the shared item, then the
/// permitted top-level fallback. A shared group answers every frame that
/// declares no per-frame value, so the ladder is split: the frame's own
/// group beats the shared window and the top-level rescale, the shared
/// window beats the top level, and the top-level rescale answers the frame
/// whose shared item names no rescale.
fn precedence_fixture() -> MetadataSet {
    let mut metadata = enhanced(
        vec![
            frame_item(vec![
                rescale_group(Some("1"), Some("10")),
                window_group("1", "10", None),
            ]),
            frame_item(vec![]),
        ],
        Some(vec![window_group("3", "30", None)]),
    );
    insert(&mut metadata, RESCALE_INTERCEPT, text(VR::DS, "50"));
    insert(&mut metadata, RESCALE_SLOPE, text(VR::DS, "5"));
    metadata
}

#[test]
fn per_frame_rescale_and_windows_beat_a_contradicting_top_level() {
    let metadata = contradiction_fixture();
    for (tag, expected) in [
        (RESCALE_SLOPE, "3"),
        (RESCALE_INTERCEPT, "0"),
        (WINDOW_CENTER, "40"),
        (WINDOW_WIDTH, "400"),
        (VOI_FUNCTION, "SIGMOID"),
    ] {
        assert_eq!(
            metadata.get(tag).and_then(MetadataElement::semantic_text),
            Some(vec![expected])
        );
    }
    let multi = require(MultiframeMetadata::new(&metadata));

    // Frame 0: its own rescale 1 and -1024, never the top level's 3 and 0.
    let (slope, intercept) = require(frame_rescale(&multi, 0));
    assert_eq!(bits(slope), bits(1.0));
    assert_eq!(bits(intercept), bits(-1024.0));
    // Its own LINEAR window 40 and 400, never a dropped or top-level pair.
    let (centers, widths) = require(frame_window_slots(&multi, 0));
    assert_eq!(
        centers.first().copied().flatten().map(bits),
        Some(bits(40.0))
    );
    assert_eq!(
        widths.first().copied().flatten().map(bits),
        Some(bits(400.0))
    );
    assert_eq!(require(frame_voi_function(&multi, 0)), VoiFunction::Linear);

    // Frame 1: its own rescale 2 and 0 and window 2000 and 400.
    let (slope, intercept) = require(frame_rescale(&multi, 1));
    assert_eq!(bits(slope), bits(2.0));
    assert_eq!(bits(intercept), bits(0.0));
    let (centers, widths) = require(frame_window_slots(&multi, 1));
    assert_eq!(
        centers.first().copied().flatten().map(bits),
        Some(bits(2000.0))
    );
    assert_eq!(
        widths.first().copied().flatten().map(bits),
        Some(bits(400.0))
    );
    assert_eq!(require(frame_voi_function(&multi, 1)), VoiFunction::Linear);
}

#[test]
fn resolution_precedence_is_per_frame_then_shared_then_top() {
    // PS3.3 C.7.6.16. The shared item answers frame 1, the top level answers
    // frame 2, and frame 0's own group beats both.
    let metadata = precedence_fixture();
    let multi = require(MultiframeMetadata::new(&metadata));

    let (slope, intercept) = require(frame_rescale(&multi, 0));
    assert_eq!(bits(slope), bits(1.0));
    assert_eq!(bits(intercept), bits(10.0));
    let (slope, intercept) = require(frame_rescale(&multi, 1));
    assert_eq!(bits(slope), bits(5.0));
    assert_eq!(bits(intercept), bits(50.0));

    let (centers, widths) = require(frame_window_slots(&multi, 0));
    assert_eq!(
        centers.first().copied().flatten().map(bits),
        Some(bits(1.0))
    );
    assert_eq!(
        widths.first().copied().flatten().map(bits),
        Some(bits(10.0))
    );
    let (centers, widths) = require(frame_window_slots(&multi, 1));
    assert_eq!(
        centers.first().copied().flatten().map(bits),
        Some(bits(3.0))
    );
    assert_eq!(
        widths.first().copied().flatten().map(bits),
        Some(bits(30.0))
    );
}

#[test]
fn empty_slots_keep_positions_and_the_first_usable_pair_wins() {
    // PS3.3 C.11.2.1.2.2. Window Center, Window Width and the explanation
    // pair by position, so an empty first value moves nothing. The local
    // caller keeps the empty slot and selects the first slot holding both a
    // centre and a width, here slot 1.
    let metadata = enhanced(
        vec![frame_item(vec![(
            FRAME_VOI_LUT_SEQUENCE,
            group_element(vec![
                (WINDOW_CENTER, texts(VR::DS, &["", "80"])),
                (WINDOW_WIDTH, texts(VR::DS, &["", "20"])),
            ]),
        )])],
        None,
    );
    let multi = require(MultiframeMetadata::new(&metadata));

    let slots = require(resolved_slots(
        &multi,
        0,
        FRAME_VOI_LUT_SEQUENCE,
        WINDOW_CENTER,
    ));
    assert_eq!(slots, vec!["", "80"]);
    let (centers, widths) = require(frame_window_slots(&multi, 0));
    assert_eq!(centers.first().copied().flatten(), None);
    assert_eq!(
        centers.get(1).copied().flatten().map(bits),
        Some(bits(80.0))
    );
    assert_eq!(widths.first().copied().flatten(), None);
    assert_eq!(widths.get(1).copied().flatten().map(bits), Some(bits(20.0)));
    assert_eq!(first_usable_window_index(&centers, &widths), 1);
    // A frame whose group names no function draws LINEAR.
    assert_eq!(require(frame_voi_function(&multi, 0)), VoiFunction::Linear);
}

#[test]
fn a_slot_holding_a_centre_without_a_width_is_not_usable() {
    // PS3.3 C.11.2.1.2.2. A usable pair needs both a centre and a width,
    // so a slot holding a centre and no width is not usable and the
    // search moves past it to the first slot holding both, here slot 1.
    // A rule that stopped at the first slot holding a centre would pair
    // centre 10 with width None and answer 0.
    let metadata = enhanced(
        vec![frame_item(vec![(
            FRAME_VOI_LUT_SEQUENCE,
            group_element(vec![
                (WINDOW_CENTER, texts(VR::DS, &["10", "80"])),
                (WINDOW_WIDTH, texts(VR::DS, &["", "20"])),
            ]),
        )])],
        None,
    );
    let multi = require(MultiframeMetadata::new(&metadata));

    let (centers, widths) = require(frame_window_slots(&multi, 0));
    assert_eq!(
        centers.first().copied().flatten().map(bits),
        Some(bits(10.0))
    );
    assert_eq!(widths.first().copied().flatten(), None);
    assert_eq!(
        centers.get(1).copied().flatten().map(bits),
        Some(bits(80.0))
    );
    assert_eq!(widths.get(1).copied().flatten().map(bits), Some(bits(20.0)));
    assert_eq!(first_usable_window_index(&centers, &widths), 1);
}

#[test]
fn a_slot_holding_a_width_without_a_centre_is_not_usable() {
    // The mirror of the centre-only case, PS3.3 C.11.2.1.2.2: slot 0 holds a
    // width and no centre, so it is not usable either and the search moves
    // to slot 1. A rule that stopped at the first slot holding a width would
    // answer 0.
    let metadata = enhanced(
        vec![frame_item(vec![(
            FRAME_VOI_LUT_SEQUENCE,
            group_element(vec![
                (WINDOW_CENTER, texts(VR::DS, &["", "80"])),
                (WINDOW_WIDTH, texts(VR::DS, &["40", "20"])),
            ]),
        )])],
        None,
    );
    let multi = require(MultiframeMetadata::new(&metadata));

    let (centers, widths) = require(frame_window_slots(&multi, 0));
    assert_eq!(centers.first().copied().flatten(), None);
    assert_eq!(
        widths.first().copied().flatten().map(bits),
        Some(bits(40.0))
    );
    assert_eq!(first_usable_window_index(&centers, &widths), 1);
}

#[test]
fn an_all_empty_pair_has_no_usable_index() {
    // Every slot empty carries no number. The slots are still reported, and
    // the usable-index search falls back to 0, the local caller's own rule.
    let metadata = enhanced(
        vec![frame_item(vec![(
            FRAME_VOI_LUT_SEQUENCE,
            group_element(vec![
                (WINDOW_CENTER, texts(VR::DS, &[""])),
                (WINDOW_WIDTH, texts(VR::DS, &[""])),
            ]),
        )])],
        None,
    );
    let multi = require(MultiframeMetadata::new(&metadata));

    let (centers, widths) = require(frame_window_slots(&multi, 0));
    assert_eq!(centers.first().copied().flatten(), None);
    assert_eq!(widths.first().copied().flatten(), None);
    assert_eq!(first_usable_window_index(&centers, &widths), 0);
}

#[test]
fn a_slot_that_is_not_a_usable_decimal_is_refused() {
    // A value that is not a Decimal String number is refused, not skipped,
    // so a later valid slot cannot quietly take its position. A non-text
    // value is refused the same way.
    let metadata = enhanced(
        vec![frame_item(vec![(
            FRAME_VOI_LUT_SEQUENCE,
            group_element(vec![(WINDOW_CENTER, texts(VR::DS, &["40", "abc"]))]),
        )])],
        None,
    );
    let multi = require(MultiframeMetadata::new(&metadata));

    assert_eq!(
        decimal_slots(&multi, 0, FRAME_VOI_LUT_SEQUENCE, WINDOW_CENTER),
        Err(FramePresentationError::Attribute)
    );
    assert_eq!(
        resolved_decimals(&multi, 0, FRAME_VOI_LUT_SEQUENCE, WINDOW_CENTER),
        Err(FramePresentationError::Attribute)
    );

    let not_text = enhanced(
        vec![frame_item(vec![(
            FRAME_VOI_LUT_SEQUENCE,
            group_element(vec![(
                WINDOW_CENTER,
                MetadataElement::from_primitive(VR::US, &PrimitiveValue::U16(vec![7].into())),
            )]),
        )])],
        None,
    );
    let multi = require(MultiframeMetadata::new(&not_text));
    assert_eq!(
        resolved_slots(&multi, 0, FRAME_VOI_LUT_SEQUENCE, WINDOW_CENTER),
        Err(FramePresentationError::Attribute)
    );
}

#[test]
fn a_missing_function_defaults_and_an_unknown_function_is_refused() {
    // PS3.3 C.11.2.1.2.2 names no function default in the file, so the local
    // caller's rule is LINEAR. A present function that is not one of the
    // three codes is refused, never silently defaulted.
    let metadata = enhanced(
        vec![
            frame_item(vec![window_group("1", "10", None)]),
            frame_item(vec![window_group("2", "20", Some("LINEAR_EXACT"))]),
            frame_item(vec![window_group("3", "30", Some("SIGMOID"))]),
            frame_item(vec![window_group("4", "40", Some("BROKEN"))]),
        ],
        None,
    );
    let multi = require(MultiframeMetadata::new(&metadata));

    assert_eq!(require(frame_voi_function(&multi, 0)), VoiFunction::Linear);
    assert_eq!(
        require(frame_voi_function(&multi, 1)),
        VoiFunction::LinearExact
    );
    assert_eq!(require(frame_voi_function(&multi, 2)), VoiFunction::Sigmoid);
    assert_eq!(
        frame_voi_function(&multi, 3),
        Err(FramePresentationError::Window)
    );
}

#[test]
fn a_top_level_function_answers_when_no_frame_declares_one() {
    // PS3.3 C.7.6.16 with the top-level fallback the local caller permits.
    // The frames declare groups without a function, and the top level's
    // VOI LUT Function answers.
    let mut metadata = enhanced(vec![frame_item(vec![window_group("1", "10", None)])], None);
    insert(&mut metadata, VOI_FUNCTION, text(VR::CS, "SIGMOID"));
    let multi = require(MultiframeMetadata::new(&metadata));

    assert_eq!(require(frame_voi_function(&multi, 0)), VoiFunction::Sigmoid);
    // The resolvers read text the same way wherever it stands.
    assert_eq!(
        require(resolved_text(
            &multi,
            0,
            FRAME_VOI_LUT_SEQUENCE,
            VOI_FUNCTION
        )),
        Some("SIGMOID".to_owned())
    );
}

#[test]
fn a_modality_lut_sequence_is_detected_wherever_it_stands() {
    // PS3.3 C.11.1. A Modality LUT Sequence replaces rescale, so the local
    // caller refuses the frame wherever the sequence stands: in the frame's
    // own Pixel Value Transformation Sequence, or at the top level through
    // the same fallback.
    let sequence = || MetadataElement::sequence(vec![MetadataSet::new()]);
    let with_own = enhanced(
        vec![
            frame_item(vec![(
                PIXEL_VALUE_TRANSFORMATION,
                group_element(vec![(MODALITY_LUT_SEQUENCE, sequence())]),
            )]),
            frame_item(vec![rescale_group(Some("1"), Some("0"))]),
        ],
        None,
    );
    let multi = require(MultiframeMetadata::new(&with_own));
    assert!(require(frame_has_modality_lut_sequence(&multi, 0)));
    assert!(!require(frame_has_modality_lut_sequence(&multi, 1)));

    let mut top_level = enhanced(
        vec![frame_item(vec![rescale_group(Some("1"), Some("0"))])],
        None,
    );
    insert(&mut top_level, MODALITY_LUT_SEQUENCE, sequence());
    let multi = require(MultiframeMetadata::new(&top_level));
    assert!(require(frame_has_modality_lut_sequence(&multi, 0)));
}

#[test]
fn an_absent_rescale_is_identity_and_a_broken_pair_is_refused() {
    // PS3.3 C.11.1. An absent slope and intercept are the identity. One side
    // of the pair without the other is refused, and so is a slope that is
    // not a Decimal String number.
    let absent = enhanced(vec![frame_item(vec![])], None);
    let multi = require(MultiframeMetadata::new(&absent));
    let (slope, intercept) = require(frame_rescale(&multi, 0));
    assert_eq!(bits(slope), bits(1.0));
    assert_eq!(bits(intercept), bits(0.0));

    let slope_only = enhanced(vec![frame_item(vec![rescale_group(Some("2"), None)])], None);
    let multi = require(MultiframeMetadata::new(&slope_only));
    assert_eq!(
        frame_rescale(&multi, 0),
        Err(FramePresentationError::Window)
    );

    let intercept_only = enhanced(vec![frame_item(vec![rescale_group(None, Some("7"))])], None);
    let multi = require(MultiframeMetadata::new(&intercept_only));
    assert_eq!(
        frame_rescale(&multi, 0),
        Err(FramePresentationError::Window)
    );

    let not_a_number = enhanced(
        vec![frame_item(vec![rescale_group(Some("abc"), Some("0"))])],
        None,
    );
    let multi = require(MultiframeMetadata::new(&not_a_number));
    assert_eq!(
        frame_rescale(&multi, 0),
        Err(FramePresentationError::Attribute)
    );
}

#[test]
fn group_has_answers_presence_for_the_callers_own_refusal_policy() {
    // The presence check behind the local VOI LUT Sequence and Modality LUT
    // Sequence refusals. Absent everywhere is false, present per-frame is
    // true, present only at the top level is true through the same fallback.
    let with_own = enhanced(
        vec![frame_item(vec![(
            FRAME_VOI_LUT_SEQUENCE,
            group_element(vec![(VOI_FUNCTION, text(VR::CS, "LINEAR"))]),
        )])],
        None,
    );
    let multi = require(MultiframeMetadata::new(&with_own));
    assert!(require(group_has(
        &multi,
        0,
        FRAME_VOI_LUT_SEQUENCE,
        VOI_FUNCTION
    )));

    let mut top_level = enhanced(vec![frame_item(vec![])], None);
    insert(&mut top_level, VOI_FUNCTION, text(VR::CS, "LINEAR"));
    let multi = require(MultiframeMetadata::new(&top_level));
    assert!(require(group_has(
        &multi,
        0,
        FRAME_VOI_LUT_SEQUENCE,
        VOI_FUNCTION
    )));

    let nowhere = enhanced(vec![frame_item(vec![])], None);
    let multi = require(MultiframeMetadata::new(&nowhere));
    assert!(!require(group_has(
        &multi,
        0,
        FRAME_VOI_LUT_SEQUENCE,
        VOI_FUNCTION
    )));
}

// ---------------------------------------------------------------------------
// The open_frame agreement fixture
// ---------------------------------------------------------------------------

#[test]
fn open_frame_and_the_shared_resolvers_agree_where_their_policies_share() {
    // PS3.3 C.7.6.16.2.9 and C.7.6.16.2.10. A complete per-frame group, no
    // sequences and no empty slots, the one case the two resolver stacks
    // read the same way. `open_frame` selects slot 0, and with no empty slot
    // the first usable slot is 0, so the two readings must agree. The
    // deliberately different cases, the sequence support and the empty-slot
    // and index policy, are named in the module documentation and are not
    // merged away.
    let parsed = require(parse_part10(&require(enhanced_part10())));
    let metadata = require(project_metadata(&parsed));
    let multi = require(MultiframeMetadata::new(&metadata));

    for (frame, slope, intercept, center, width, function) in [
        (
            0u32,
            1.0f32,
            -1024.0f32,
            40.0f32,
            400.0f32,
            VoiFunction::Linear,
        ),
        (
            1u32,
            2.0f32,
            0.0f32,
            2000.0f32,
            400.0f32,
            VoiFunction::LinearExact,
        ),
    ] {
        let opened = require(open_frame(&parsed, frame));

        // Stage 1 agrees: PS3.3 C.11.1, the frame's own rescale.
        let opened_rescale = opened
            .modality()
            .rescale()
            .map(|(slope, intercept)| (bits(slope), bits(intercept)));
        let (shared_slope, shared_intercept) =
            require(frame_rescale(&multi, usize::try_from(frame).unwrap_or(0)));
        assert_eq!(opened_rescale, Some((bits(slope), bits(intercept))));
        assert_eq!(
            opened_rescale,
            Some((bits(shared_slope), bits(shared_intercept)))
        );

        // Stage 2 agrees: PS3.3 C.11.2.1.2, the frame's own window pair and
        // function, read through the shared slot resolvers.
        let WindowInput::Transform(voi) = opened.window() else {
            unreachable!("the fixture declares a window")
        };
        let opened_window = voi
            .window()
            .map(|(center, width, function)| (bits(center), bits(width), function));
        let (centers, widths) = require(frame_window_slots(
            &multi,
            usize::try_from(frame).unwrap_or(0),
        ));
        let at = first_usable_window_index(&centers, &widths);
        let shared_function = require(frame_voi_function(
            &multi,
            usize::try_from(frame).unwrap_or(0),
        ));
        let shared_window = centers
            .get(at)
            .copied()
            .flatten()
            .zip(widths.get(at).copied().flatten())
            .map(|(center, width)| (bits(center), bits(width), shared_function));
        assert_eq!(opened_window, Some((bits(center), bits(width), function)));
        assert_eq!(opened_window, shared_window);
    }
}

fn enhanced_part10() -> Result<Vec<u8>, String> {
    let frame_group = |slope: &str,
                       intercept: &str,
                       center: &str,
                       width: &str,
                       function: &str|
     -> Result<Vec<u8>, String> {
        let voi_body = concat_bytes(&[
            &short_le((0x0028, 0x1050), *b"DS", &text_pad(center))?,
            &short_le((0x0028, 0x1051), *b"DS", &text_pad(width))?,
            &short_le((0x0028, 0x1056), *b"CS", &text_pad(function))?,
        ]);
        let pvt_body = concat_bytes(&[
            &short_le((0x0028, 0x1052), *b"DS", &text_pad(intercept))?,
            &short_le((0x0028, 0x1053), *b"DS", &text_pad(slope))?,
        ]);
        // Ascending tag order inside the item: 9132 before 9145.
        Ok(concat_bytes(&[
            &long_le((0x0028, 0x9132), *b"SQ", &item(&voi_body)?)?,
            &long_le((0x0028, 0x9145), *b"SQ", &item(&pvt_body)?)?,
        ]))
    };
    let per_frame = concat_bytes(&[
        &item(&frame_group("1", "-1024", "40", "400", "LINEAR")?)?,
        &item(&frame_group("2", "0", "2000", "400", "LINEAR_EXACT")?)?,
    ]);
    let mut data = image_pixels("MONOCHROME2")?;
    data.extend(short_le((0x0028, 0x0008), *b"IS", &text_pad("2"))?);
    data.extend(long_le((0x5200, 0x9230), *b"SQ", &per_frame)?);
    part10(data)
}

fn image_pixels(photometric: &str) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    data.extend(short_le(
        (0x0008, 0x0016),
        *b"UI",
        &ui(b"1.2.840.10008.5.1.4.1.1.2"),
    )?);
    data.extend(short_le((0x0028, 0x0002), *b"US", &1_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0004), *b"CS", &text_pad(photometric))?);
    data.extend(short_le((0x0028, 0x0010), *b"US", &1_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0011), *b"US", &1_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0100), *b"US", &16_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0101), *b"US", &16_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0102), *b"US", &15_u16.to_le_bytes())?);
    data.extend(short_le((0x0028, 0x0103), *b"US", &0_u16.to_le_bytes())?);
    Ok(data)
}

fn part10(data: Vec<u8>) -> Result<Vec<u8>, String> {
    let mut bytes = vec![0_u8; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(file_meta()?);
    bytes.extend(data);
    Ok(bytes)
}

fn file_meta() -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    body.extend(long_le((0x0002, 0x0001), *b"OB", &[0, 1])?);
    body.extend(short_le(
        (0x0002, 0x0002),
        *b"UI",
        &ui(b"1.2.840.10008.5.1.4.1.1.2"),
    )?);
    body.extend(short_le((0x0002, 0x0003), *b"UI", &ui(b"2.25.1"))?);
    body.extend(short_le(
        (0x0002, 0x0010),
        *b"UI",
        &ui(b"1.2.840.10008.1.2.1"),
    )?);
    body.extend(short_le((0x0002, 0x0012), *b"UI", &ui(b"2.25.2"))?);
    let length = u32::try_from(body.len()).map_err(|_| "meta length".to_owned())?;
    let mut meta = short_le((0x0002, 0x0000), *b"UL", &length.to_le_bytes())?;
    meta.extend(body);
    Ok(meta)
}

fn ui(text: &[u8]) -> Vec<u8> {
    let mut value = text.to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(0);
    }
    value
}

fn text_pad(text: &str) -> Vec<u8> {
    let mut value = text.as_bytes().to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(b' ');
    }
    value
}

fn short_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element".to_owned());
    }
    let length = u16::try_from(value.len()).map_err(|_| "element length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

fn long_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element".to_owned());
    }
    let length = u32::try_from(value.len()).map_err(|_| "element length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&[0, 0]);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

fn item(content: &[u8]) -> Result<Vec<u8>, String> {
    let length = u32::try_from(content.len()).map_err(|_| "item length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0xFFFE_u16.to_le_bytes());
    bytes.extend_from_slice(&0xE000_u16.to_le_bytes());
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(content);
    Ok(bytes)
}

fn concat_bytes(parts: &[&[u8]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for part in parts {
        bytes.extend_from_slice(part);
    }
    bytes
}

const LUT_DESCRIPTOR: Tag = Tag(0x0028, 0x3002);
const LUT_DATA: Tag = Tag(0x0028, 0x3006);
const VOI_LUT_SEQUENCE: Tag = Tag(0x0028, 0x3010);

/// One LUT item, PS3.3 C.11.1.1.1 and C.11.2.1.1: the three-value LUT
/// Descriptor as US words and the LUT Data as US words.
fn lut_item(descriptor: [u16; 3], data: &[u16]) -> MetadataSet {
    let mut item = MetadataSet::new();
    insert(
        &mut item,
        LUT_DESCRIPTOR,
        MetadataElement::from_primitive(
            VR::US,
            &PrimitiveValue::U16(descriptor.iter().copied().collect()),
        ),
    );
    insert(
        &mut item,
        LUT_DATA,
        MetadataElement::from_primitive(
            VR::US,
            &PrimitiveValue::U16(data.iter().copied().collect()),
        ),
    );
    item
}

/// The bit patterns of `values` through one stage's `apply`.
fn drawn(values: &[f32], apply: impl Fn(f32) -> f32) -> Vec<u32> {
    values.iter().map(|value| bits(apply(*value))).collect()
}

#[test]
fn frame_modality_lut_returns_the_item_that_wins_over_rescale() {
    // PS3.3 C.11.1 and C.11.1.1.1. Frame 0's own Pixel Value
    // Transformation Sequence carries a Modality LUT Sequence item with
    // descriptor 4 entries, first mapped 2, 16 bits, data [10, 20, 30, 40],
    // beside Rescale Slope 2 and Intercept 7, which the sequence overrides.
    // Stored [0, 2, 3, 5, 7]: 0 is below the first mapped value and takes
    // the first entry, 10. 2 is entry 0, 10. 3 is entry 1, 20. 5 is entry 3,
    // the last, 40. 7 is past the last and takes the last entry, 40. The
    // incumbent's `lut[e]` without subtracting the first mapped value gives
    // [10, 30, 40, 40, 40]. Frame 1 carries rescale only and has no item.
    let metadata = enhanced(
        vec![
            frame_item(vec![(
                PIXEL_VALUE_TRANSFORMATION,
                group_element(vec![
                    (
                        MODALITY_LUT_SEQUENCE,
                        MetadataElement::sequence(vec![lut_item([4, 2, 16], &[10, 20, 30, 40])]),
                    ),
                    (RESCALE_SLOPE, text(VR::DS, "2")),
                    (RESCALE_INTERCEPT, text(VR::DS, "7")),
                ]),
            )]),
            frame_item(vec![rescale_group(Some("1"), Some("0"))]),
        ],
        None,
    );
    let multi = require(MultiframeMetadata::new(&metadata));
    let Some(lut) = require(frame_modality_lut(&multi, 0, false)) else {
        unreachable!("frame 0 carries a Modality LUT Sequence item")
    };
    assert_eq!(lut.values(), &[10.0, 20.0, 30.0, 40.0]);
    let modality = require(ModalityTransform::new(Some(lut), Some(2.0), Some(7.0)));
    assert_eq!(
        drawn(&[0.0, 2.0, 3.0, 5.0, 7.0], |x| modality.apply(Stored(x)).0),
        drawn(&[10.0, 10.0, 20.0, 40.0, 40.0], |x| x)
    );
    assert_eq!(require(frame_modality_lut(&multi, 1, false)), None);
}

#[test]
fn frame_modality_lut_reads_the_first_mapped_value_by_pixel_representation() {
    // PS3.3 C.11.1.1.1: the descriptor's second value is US or SS as Pixel
    // Representation is 0 or 1. Raw 0xFFFE is -2 signed and 65534 unsigned.
    // Data [10, 20, 30, 40]. Signed: stored -1 is entry 1, 20. Unsigned:
    // stored -1 is below 65534 and takes the first entry, 10.
    let mut metadata = enhanced(vec![frame_item(vec![])], None);
    insert(
        &mut metadata,
        MODALITY_LUT_SEQUENCE,
        MetadataElement::sequence(vec![lut_item([4, 0xFFFE, 16], &[10, 20, 30, 40])]),
    );
    let multi = require(MultiframeMetadata::new(&metadata));
    for (signed, expected) in [(true, 20.0_f32), (false, 10.0_f32)] {
        let lut = require(frame_modality_lut(&multi, 0, signed));
        let modality = require(ModalityTransform::new(lut, None, None));
        assert_eq!(bits(modality.apply(Stored(-1.0)).0), bits(expected));
    }
}

#[test]
fn frame_voi_lut_reads_the_first_mapped_value_by_the_voi_input() {
    // PS3.3 C.11.2.1.1: the VOI LUT Descriptor's second value is SS when the
    // VOI input, the modality output, can be negative. Frame 0 stores
    // unsigned pixels with Rescale Intercept -1024, so the input can be
    // negative and raw 0xFFFE is -2. Descriptor 4 entries, 8 bits, data
    // [0, 85, 170, 255]. Modality [-3, -2, -1, 0, 1, 2]: -3 is below the
    // first mapped value, 0. -2 is entry 0, 0. -1 entry 1, 85. 0 entry 2,
    // 170. 1 entry 3, 255. 2 is past the last, 255. The frame also carries
    // a window pair, which the item governs over, `open_frame`'s rule.
    //
    // Frame 1 has rescale 1 and 0 over unsigned pixels, so the input is not
    // negative and the same raw word is 65534: modality -1 is below it and
    // draws the first entry, 0, and 65535 is entry 1, 85.
    let voi_group = || {
        (
            FRAME_VOI_LUT_SEQUENCE,
            group_element(vec![
                (
                    VOI_LUT_SEQUENCE,
                    MetadataElement::sequence(vec![lut_item([4, 0xFFFE, 8], &[0, 85, 170, 255])]),
                ),
                (WINDOW_CENTER, text(VR::DS, "40")),
                (WINDOW_WIDTH, text(VR::DS, "400")),
            ]),
        )
    };
    let metadata = enhanced(
        vec![
            frame_item(vec![rescale_group(Some("1"), Some("-1024")), voi_group()]),
            frame_item(vec![rescale_group(Some("1"), Some("0")), voi_group()]),
            frame_item(vec![rescale_group(Some("1"), Some("-1024"))]),
        ],
        None,
    );
    let multi = require(MultiframeMetadata::new(&metadata));
    let voi_of = |lut| {
        require(VoiTransform::new(
            Some(lut),
            &[],
            &[],
            0,
            VoiFunction::Linear,
            0.0,
            255.0,
        ))
    };

    let Some(lut) = require(frame_voi_lut(&multi, 0, false)) else {
        unreachable!("frame 0 carries a VOI LUT Sequence item")
    };
    let voi = voi_of(lut);
    assert_eq!(
        drawn(&[-3.0, -2.0, -1.0, 0.0, 1.0, 2.0], |x| voi
            .apply(Modality(x))
            .0),
        drawn(&[0.0, 0.0, 85.0, 170.0, 255.0, 255.0], |x| x)
    );

    let Some(lut) = require(frame_voi_lut(&multi, 1, false)) else {
        unreachable!("frame 1 carries a VOI LUT Sequence item")
    };
    let voi = voi_of(lut);
    assert_eq!(
        drawn(&[-1.0, 65535.0], |x| voi.apply(Modality(x)).0),
        drawn(&[0.0, 85.0], |x| x)
    );

    assert_eq!(require(frame_voi_lut(&multi, 2, false)), None);
}

#[test]
fn an_unusable_lut_item_is_an_attribute_refusal() {
    // PS3.3 C.11.1.1.1 and C.11.2.1.1. A present sequence with no item, an
    // item without its LUT Data, and a descriptor declaring 12 bits per
    // entry, outside the 8 or 16 the two sections allow, are refused and
    // never read as an absent LUT.
    let cases = [
        MetadataElement::sequence(vec![]),
        MetadataElement::sequence(vec![{
            let mut item = MetadataSet::new();
            insert(
                &mut item,
                LUT_DESCRIPTOR,
                MetadataElement::from_primitive(
                    VR::US,
                    &PrimitiveValue::U16([2_u16, 0, 8].into_iter().collect()),
                ),
            );
            item
        }]),
        MetadataElement::sequence(vec![lut_item([2, 0, 12], &[0, 1])]),
    ];
    for sequence in cases {
        let mut modality = enhanced(vec![frame_item(vec![])], None);
        insert(&mut modality, MODALITY_LUT_SEQUENCE, sequence.clone());
        let multi = require(MultiframeMetadata::new(&modality));
        assert_eq!(
            frame_modality_lut(&multi, 0, false),
            Err(FramePresentationError::Attribute)
        );

        let mut voi = enhanced(vec![frame_item(vec![])], None);
        insert(&mut voi, VOI_LUT_SEQUENCE, sequence);
        let multi = require(MultiframeMetadata::new(&voi));
        assert_eq!(
            frame_voi_lut(&multi, 0, false),
            Err(FramePresentationError::Attribute)
        );
    }
}

#[test]
fn a_zero_length_lut_sequence_in_a_part10_file_is_refused() {
    // PS3.3 C.11.1 and C.11.2: Modality LUT Sequence and VOI LUT Sequence
    // are Type 1C, so a present one carries an item. A zero-length SQ
    // element in a real Explicit VR Little Endian file is a present sequence
    // with no item, and both resolvers refuse it as `open_frame` does,
    // rather than reading it as absent and falling through to rescale or a
    // window pair.
    let mut data = require(image_pixels("MONOCHROME2"));
    data.extend(require(long_le((0x0028, 0x3000), *b"SQ", &[])));
    data.extend(require(long_le((0x0028, 0x3010), *b"SQ", &[])));
    let parsed = require(parse_part10(&require(part10(data))));
    let metadata = require(project_metadata(&parsed));
    let multi = require(MultiframeMetadata::new(&metadata));
    assert_eq!(
        frame_modality_lut(&multi, 0, false),
        Err(FramePresentationError::Attribute)
    );
    assert_eq!(
        frame_voi_lut(&multi, 0, false),
        Err(FramePresentationError::Attribute)
    );
    assert!(matches!(
        open_frame(&parsed, 0),
        Err(ocelli_dicom::FrameOpenError::Attribute {
            group: 0x0028,
            element: 0x3000
        })
    ));
}

#[test]
fn frame_voi_lut_selects_the_first_item() {
    // PS3.3 C.11.2.1.2.2 lets a VOI LUT Sequence carry several items as
    // alternative views, and `open_frame` applies the first. Two items, both
    // 4 entries from 0 at 8 bits, data [0, 85, 170, 255] then
    // [255, 170, 85, 0]: modality 1 draws 85 from the first and 170 from the
    // second.
    let mut metadata = enhanced(vec![frame_item(vec![])], None);
    insert(
        &mut metadata,
        VOI_LUT_SEQUENCE,
        MetadataElement::sequence(vec![
            lut_item([4, 0, 8], &[0, 85, 170, 255]),
            lut_item([4, 0, 8], &[255, 170, 85, 0]),
        ]),
    );
    let multi = require(MultiframeMetadata::new(&metadata));
    let Some(lut) = require(frame_voi_lut(&multi, 0, false)) else {
        unreachable!("the frame carries a VOI LUT Sequence")
    };
    assert_eq!(lut.values(), &[0.0, 85.0, 170.0, 255.0]);
}

#[test]
fn frame_voi_lut_without_rescale_follows_pixel_representation() {
    // PS3.3 C.11.2.1.1: with no rescale the VOI input is the stored value,
    // so the descriptor's second value is SS when Pixel Representation is 1
    // and US when it is 0. Raw 0xFFFE, data [0, 85, 170, 255] at 8 bits.
    // Signed: first mapped -2, modality -1 is entry 1, 85. Unsigned: first
    // mapped 65534, modality -1 is below it and draws the first entry, 0.
    let mut metadata = enhanced(vec![frame_item(vec![])], None);
    insert(
        &mut metadata,
        VOI_LUT_SEQUENCE,
        MetadataElement::sequence(vec![lut_item([4, 0xFFFE, 8], &[0, 85, 170, 255])]),
    );
    let multi = require(MultiframeMetadata::new(&metadata));
    for (signed, expected) in [(true, 85.0_f32), (false, 0.0_f32)] {
        let Some(lut) = require(frame_voi_lut(&multi, 0, signed)) else {
            unreachable!("the frame carries a VOI LUT Sequence")
        };
        let voi = require(VoiTransform::new(
            Some(lut),
            &[],
            &[],
            0,
            VoiFunction::Linear,
            0.0,
            255.0,
        ));
        assert_eq!(bits(voi.apply(Modality(-1.0)).0), bits(expected));
    }
}
