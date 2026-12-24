//! F-151 synthetic pre-display stack fixtures.
//!
//! PS3.3 C.11.2.1.2 and HLD 18.2 give LINEAR at centre 128 and width
//! 256. The lower input is 0, the upper input is 255, and between them
//! ((x - 127.5) / 255 + 0.5) * 255 equals x. HLD 18.4 specifies the byte
//! output. Inversion gives 255 - x. Fit puts the two texel centres at
//! 0.5 and 1.5 CSS pixels. The horizontal flip exchanges their positions.
//! The digest constants were calculated through Python's hashlib from
//! literal RGBA bytes and the F-015 length framing, independently of Rust.

use ocelli_core::Stored;
use ocelli_pixel::{
    LutChain, PhotometricInterpretation, PresentationLutEvidence, PresentationLutShape,
};
use ocelli_render::attestation::{AttestationError, StackAttestationSource, render_attested_stack};
use ocelli_render::cpu::RasterError;
use ocelli_viewport::boundary::{
    INVERT_INVERSE, KIND_FIT, KIND_FLIP_HORIZONTAL, KIND_SET_INVERT, KIND_SET_WINDOW,
    VOI_FUNCTION_LINEAR,
};
use ocelli_viewport::commands::StackViewport;
use ocelli_viewport::presentation::{Colormap, Presentation};
use ocelli_viewport::scroll::StackSequence;

const SERIES: &str = "2.25.100";
const INSTANCE: &str = "2.25.101";
const BLACK_WHITE: [u8; 8] = [0, 0, 0, 255, 255, 255, 255, 255];
const FLIPPED_INVERTED: [u8; 8] = [63, 63, 63, 255, 191, 191, 191, 255];
const FIRST_SHA256: &str = "b6f10d23ab4889f5dff8bf01382beca7f7876947b839f38ba8fc0f4bdab87ab4";
const NEXT_SHA256: &str = "271d3473b7f4d368db417630745ab6f8d200668730742f901b88186ef7a60894";
const DIFFERENT_INSTANCE_SHA256: &str =
    "c37ab9f35fc75945be60a1eccd9417b80a441c002d3a6218a66febe7f831e250";

fn source<'a>(
    instance_uid: &'a str,
    frame_index: u32,
    stored: &'a [Stored],
) -> StackAttestationSource<'a> {
    StackAttestationSource {
        series_uid: SERIES,
        instance_uid,
        frame_index,
        stored,
    }
}

fn apply(viewport: &mut StackViewport, kind: u16, payload: &[u8]) -> Result<(), String> {
    let mut wire = Vec::new();
    wire.extend(kind.to_le_bytes());
    wire.extend(viewport.id().to_le_bytes());
    wire.extend(
        u32::try_from(payload.len())
            .map_err(|err| err.to_string())?
            .to_le_bytes(),
    );
    wire.extend(payload);
    viewport
        .apply_commands(&wire)
        .map_err(|err| format!("{err:?}"))?;
    Ok(())
}

fn fit(viewport: &mut StackViewport) -> Result<(), String> {
    let mut fit = Vec::new();
    fit.extend(2_f64.to_le_bytes());
    fit.extend(1_f64.to_le_bytes());
    fit.extend(2_u32.to_le_bytes());
    fit.extend(1_u32.to_le_bytes());
    apply(viewport, KIND_FIT, &fit)
}

fn fitted() -> Result<StackViewport, String> {
    let mut viewport = StackViewport::try_identity(1).map_err(|err| format!("{err:?}"))?;
    fit(&mut viewport)?;
    let mut window = Vec::new();
    window.extend(128_f64.to_le_bytes());
    window.extend(256_f64.to_le_bytes());
    window.push(VOI_FUNCTION_LINEAR);
    apply(&mut viewport, KIND_SET_WINDOW, &window)?;
    Ok(viewport)
}

#[test]
fn record_and_output_follow_the_applied_source_and_presentation()
-> Result<(), Box<dyn std::error::Error>> {
    let mut viewport = fitted()?;
    let first_samples = [Stored(0.0), Stored(255.0)];
    let next_samples = [Stored(64.0), Stored(192.0)];
    let first_source = source(INSTANCE, 0, &first_samples);
    let next_source = source(INSTANCE, 1, &next_samples);
    let first_state = viewport.snapshot().map_err(|err| format!("{err:?}"))?;
    let first = render_attested_stack(&viewport, first_source, 1.0)?;
    assert_eq!(first.rgba(), BLACK_WHITE);
    assert_eq!(first.attestation().extent, [2, 1]);
    assert_eq!(first.attestation().output_algorithm, "sha256-rgba8-v1");
    assert_eq!(first.attestation().output_sha256, FIRST_SHA256);
    assert_eq!(
        first.attestation().pipeline_sha256,
        "82742c635439abff8a68d6aa2304f088794b39db9152b441bcbfc78d6c1f2745"
    );
    assert_eq!(
        first.attestation().engine_version,
        env!("CARGO_PKG_VERSION")
    );

    apply(&mut viewport, KIND_FLIP_HORIZONTAL, &[1])?;
    apply(&mut viewport, KIND_SET_INVERT, &[INVERT_INVERSE])?;
    let next_state = viewport.snapshot().map_err(|err| format!("{err:?}"))?;
    let next = render_attested_stack(&viewport, next_source, 1.0)?;
    assert_eq!(next.rgba(), FLIPPED_INVERTED);
    assert_eq!(next.attestation().output_sha256, NEXT_SHA256);

    for (result, input, exact_state) in [
        (&first, first_source, first_state),
        (&next, next_source, next_state),
    ] {
        let record = serde_json::to_value(result.attestation())?;
        assert_eq!(
            record.get("version").and_then(serde_json::Value::as_u64),
            Some(1)
        );
        assert_eq!(
            record.get("seriesUid").and_then(serde_json::Value::as_str),
            Some(SERIES)
        );
        assert_eq!(
            record
                .get("instanceUid")
                .and_then(serde_json::Value::as_str),
            Some(INSTANCE)
        );
        assert_eq!(
            record.get("frameIndex").and_then(serde_json::Value::as_u64),
            Some(u64::from(input.frame_index))
        );
        let mut replay = StackViewport::try_identity(1).map_err(|err| format!("{err:?}"))?;
        let snapshot = record
            .get("presentationState")
            .and_then(serde_json::Value::as_str)
            .ok_or("missing presentation state")?;
        assert_eq!(snapshot.as_bytes(), exact_state);
        replay
            .restore(snapshot.as_bytes())
            .map_err(|err| format!("{err:?}"))?;
        let replayed = render_attested_stack(&replay, input, 1.0)?;
        assert_eq!(replayed.rgba(), result.rgba());
        assert_eq!(
            replayed.attestation().output_sha256,
            result.attestation().output_sha256
        );
    }
    Ok(())
}

#[test]
fn a_new_instance_and_device_density_are_bound_to_the_output()
-> Result<(), Box<dyn std::error::Error>> {
    let viewport = fitted()?;
    let first_samples = [Stored(0.0), Stored(255.0)];
    let input = source("2.25.102", 0, &first_samples);
    let output = render_attested_stack(&viewport, input, 1.0)?;
    assert_eq!(output.rgba(), BLACK_WHITE);
    assert_eq!(output.attestation().instance_uid, "2.25.102");
    assert_eq!(
        output.attestation().output_sha256,
        DIFFERENT_INSTANCE_SHA256
    );
    let scaled = render_attested_stack(&viewport, input, 2.0)?;
    assert_eq!(scaled.attestation().extent, [4, 2]);
    assert_eq!(
        scaled.attestation().device_pixel_ratio.to_bits(),
        2_f64.to_bits()
    );
    let scanline = [
        0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    ];
    assert_eq!(scaled.rgba(), [scanline, scanline].concat());
    assert_ne!(
        scaled.attestation().output_sha256,
        output.attestation().output_sha256
    );
    Ok(())
}

#[test]
fn malformed_input_cannot_publish_an_attestation() -> Result<(), Box<dyn std::error::Error>> {
    let viewport = fitted()?;
    let samples = [Stored(0.0), Stored(255.0)];
    assert!(matches!(
        render_attested_stack(&viewport, source(INSTANCE, 0, &[Stored(0.0)]), 1.0),
        Err(AttestationError::Raster(RasterError::Length))
    ));
    assert!(matches!(
        render_attested_stack(&viewport, source(INSTANCE, 0, &samples), 0.0),
        Err(AttestationError::Raster(RasterError::Canvas))
    ));
    assert!(matches!(
        render_attested_stack(&viewport, source("", 0, &samples), 1.0),
        Err(AttestationError::SourceIdentity)
    ));
    let video = StackViewport::try_video(1).map_err(|err| format!("{err:?}"))?;
    assert!(matches!(
        render_attested_stack(&video, source(INSTANCE, 0, &samples), 1.0),
        Err(AttestationError::UnsupportedSource)
    ));
    Ok(())
}

#[test]
fn refuses_a_snapshot_that_would_reverse_the_live_presentation()
-> Result<(), Box<dyn std::error::Error>> {
    let viewport = fitted()?;
    let chain = viewport.presentation().chain();
    let photo = PhotometricInterpretation::Monochrome1;
    let absent = PresentationLutEvidence::Absent;
    let explicit_identity = PresentationLutEvidence::Shape(PresentationLutShape::Identity);
    let input = [Stored(0.0), Stored(255.0)];
    let frame = source(INSTANCE, 0, &input);

    // The low endpoint of MONOCHROME1 is white (PS3.3 C.7.6.3.1.2).
    // Ocelli's explicit IDENTITY control uses the stored low endpoint
    // unchanged (PS3.3 C.11.6.1.2).
    let inverted_chain =
        LutChain::new(chain.modality().clone(), chain.voi().clone(), photo, absent)
            .map_err(|err| format!("{err:?}"))?;
    for (resolved, evidence, expected) in [
        (inverted_chain, absent, [255, 255, 255, 255, 0, 0, 0, 255]),
        (chain.clone(), explicit_identity, BLACK_WHITE),
    ] {
        let presentation = Presentation::new(resolved, photo, evidence, Colormap::Grey);
        let mut control = StackViewport::new(1, presentation, StackSequence::new(&[]));
        fit(&mut control)?;
        assert_eq!(
            render_attested_stack(&control, frame, 1.0)?.rgba(),
            expected
        );
    }

    // Fit keeps the supplied chain, but snapshot restore would infer the
    // opposite polarity from this conflicting photometric declaration.
    let presentation = Presentation::new(chain.clone(), photo, absent, Colormap::Grey);
    let mut conflicting = StackViewport::new(1, presentation, StackSequence::new(&[]));
    fit(&mut conflicting)?;
    assert!(matches!(
        render_attested_stack(&conflicting, frame, 1.0),
        Err(AttestationError::InconsistentPresentation)
    ));
    Ok(())
}
