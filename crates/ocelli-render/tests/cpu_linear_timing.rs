//! Wall-clock timing for the CPU linear draw on a 512 by 512 frame.
//!
//! `#[ignore]`d because it measures time rather than behaviour. Run in
//! release only:
//!
//! ```text
//! cargo test -j 3 -p ocelli-render --release \
//!     --test cpu_linear_timing -- --ignored --nocapture
//! ```
//!
//! The two cases are the ones a magnified viewer draws: the 1x frame, where
//! the source grid and the target grid coincide, and the 2.5x frame, where
//! each source texel covers two and a half target pixels and the corner reads
//! repeat most.

use ocelli_core::Stored;
use ocelli_pixel::{
    LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence, VoiFunction,
    VoiTransform,
};
use ocelli_render::{CpuRaster, RasterGrid, RasterQuality};
use ocelli_viewport::presentation::{Colormap, Presentation};
use ocelli_viewport::view::{View, Zoom};

const SIDE: u32 = 512;
const DRAWS: usize = 50;
const PIXELS: u32 = SIDE * SIDE;

fn presentation() -> Presentation {
    let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
    assert!(modality.is_ok());
    let Ok(modality) = modality else {
        unreachable!("slope and intercept are finite");
    };
    let voi = VoiTransform::new(None, &[40.0], &[400.0], 0, VoiFunction::Linear, 0.0, 255.0);
    assert!(voi.is_ok());
    let Ok(voi) = voi else {
        unreachable!("the window is inside the VOI domain");
    };
    let chain = LutChain::new(
        modality,
        voi,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
    );
    assert!(chain.is_ok());
    let Ok(chain) = chain else {
        unreachable!("the monochrome chain is in domain");
    };
    Presentation::new(
        chain,
        PhotometricInterpretation::Monochrome2,
        PresentationLutEvidence::Absent,
        Colormap::Grey,
    )
}

/// A realistic signed CT frame: air at -1024, a body of 0 to 1500, and some
/// metal at 3000. The mix keeps both the saturating and the interpolating
/// corners frequent.
fn signed_ct() -> Vec<Stored> {
    (0..PIXELS)
        .map(|index| {
            let value = if index % 11 == 0 {
                3000.0
            } else if index % 3 == 0 {
                f32::from(u16::try_from(index % 1501).unwrap_or(0))
            } else {
                -1024.0
            };
            Stored(value)
        })
        .collect()
}

/// The full unsigned 16-bit stored range.
fn unsigned_sixteen() -> Vec<Stored> {
    (0..PIXELS)
        .map(|index| Stored(f32::from(u16::try_from(index % 65_536).unwrap_or(0))))
        .collect()
}

fn median_draw_nanos(stored: &[Stored], presentation: &Presentation, view: &View) -> u128 {
    let built = CpuRaster::open(f64::from(SIDE), f64::from(SIDE), 1.0);
    assert!(built.is_ok());
    let Ok(mut raster) = built else {
        unreachable!("the canvas is finite and positive");
    };
    assert!(raster.set_interpolation(1).is_ok());
    assert!(raster.reserve_source(SIDE, SIDE).is_ok());
    let target = raster.device();
    let bytes = usize::try_from(PIXELS).unwrap_or(0).saturating_mul(4);
    let mut out = vec![0_u8; bytes];
    let grid = RasterGrid {
        source: [SIDE, SIDE],
        target,
    };
    // Resolve the geometry and any per-draw cache once, outside the timings.
    raster.invalidate();
    let warm = raster.raster_into(
        view,
        presentation,
        stored,
        grid,
        RasterQuality::Settled {
            generation: raster.generation(),
        },
        &mut out,
    );
    assert!(warm.is_ok());
    let Ok(warm) = warm else {
        unreachable!("the warm-up draw was accepted");
    };
    assert!(warm.wrote);
    let mut samples = Vec::with_capacity(DRAWS);
    for _ in 0..DRAWS {
        raster.invalidate();
        let generation = raster.generation();
        let started = std::time::Instant::now();
        let drawn = raster.raster_into(
            view,
            presentation,
            stored,
            grid,
            RasterQuality::Settled { generation },
            &mut out,
        );
        let elapsed = started.elapsed();
        assert!(drawn.is_ok());
        let Ok(drawn) = drawn else {
            unreachable!("the timed draw was accepted");
        };
        assert!(drawn.wrote);
        samples.push(elapsed.as_nanos());
    }
    samples.sort_unstable();
    let median = samples.get(DRAWS / 2).copied().unwrap_or(0);
    std::hint::black_box(&out);
    median
}

#[test]
#[ignore = "wall-clock timing, release only"]
fn chain_apply_cost_probe() {
    // The per-corner step the linear draw performs. Reported so the frame
    // timings can be read against it.
    let presentation = presentation();
    let chain = presentation.chain();
    let stored = signed_ct();
    let mut total = 0.0_f32;
    let started = std::time::Instant::now();
    for _ in 0..DRAWS {
        for sample in &stored {
            total += chain.apply(*sample).0;
        }
    }
    let elapsed = started.elapsed();
    std::hint::black_box(total);
    let draws = u128::try_from(DRAWS).unwrap_or(u128::MAX);
    let per_call = elapsed.as_nanos() / (u128::from(PIXELS) * draws);
    println!(
        "chain.apply: {per_call} ns/call over {} calls",
        u128::from(PIXELS) * draws
    );
}

#[test]
#[ignore = "wall-clock timing, release only"]
fn linear_timing_on_a_512_frame() {
    let presentation = presentation();
    for (zoom, name) in [(None, "1x"), (Some(2.5_f64), "2.5x")] {
        let mut view = View::new();
        view.fit(f64::from(SIDE), f64::from(SIDE), SIDE, SIDE);
        if let Some(zoom) = zoom {
            view.set_zoom(Zoom::new(zoom));
        }
        for (data, label) in [
            (&signed_ct(), "signed CT"),
            (&unsigned_sixteen(), "unsigned 16-bit"),
        ] {
            let median = median_draw_nanos(data, &presentation, &view);
            let per_pixel = median / u128::from(PIXELS);
            let micros = median / 1_000;
            println!(
                "linear {name} {label}: median {median} ns ({micros} us), {per_pixel} ns/pixel, {} pixels",
                u128::from(PIXELS)
            );
        }
    }
}
