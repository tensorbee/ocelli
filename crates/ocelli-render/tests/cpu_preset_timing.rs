//! Wall-clock timing for the CPU preset table on 16-bit data, F-325.
//!
//! `#[ignore]`d because it measures time rather than behaviour. Run in
//! release only:
//!
//! ```text
//! cargo test -j 3 -p ocelli-render --release \
//!     --test cpu_preset_timing -- --ignored --nocapture
//! ```
//!
//! The three cases are the ones the widening has to serve: the old 12-bit
//! unsigned range, a realistic signed CT frame, and the full unsigned 16-bit
//! range. The median of [`DRAWS`] settled Nearest draws is reported for each.

use ocelli_core::Stored;
use ocelli_pixel::{
    LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence, VoiFunction,
    VoiTransform,
};
use ocelli_render::{CpuRaster, RasterGrid, RasterQuality};
use ocelli_viewport::presentation::{Colormap, Presentation};
use ocelli_viewport::view::View;

const SIDE: u32 = 512;
const DRAWS: usize = 200;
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

/// The old table's range: exact unsigned 12-bit samples.
fn twelve_bit() -> Vec<Stored> {
    (0..PIXELS)
        .map(|index| Stored(f32::from(u16::try_from(index % 4096).unwrap_or(0))))
        .collect()
}

/// A realistic signed CT frame: air at -1024, a body of 0 to 1500, and some
/// metal at 3000. The mix keeps the unkeyable samples frequent.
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
    assert!(raster.set_interpolation(0).is_ok());
    assert!(raster.reserve_source(SIDE, SIDE).is_ok());
    let target = raster.device();
    let bytes = usize::try_from(PIXELS).unwrap_or(0).saturating_mul(4);
    let mut out = vec![0_u8; bytes];
    let grid = RasterGrid {
        source: [SIDE, SIDE],
        target,
    };
    // Resolve the table and the cached geometry once, outside the timings.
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
fn preset_table_timing_on_real_sixteen_bit_data() {
    let mut view = View::new();
    view.fit(f64::from(SIDE), f64::from(SIDE), SIDE, SIDE);
    let presentation = presentation();
    for (name, stored) in [
        ("12-bit [0,4096)", twelve_bit()),
        ("signed CT", signed_ct()),
        ("unsigned 16-bit", unsigned_sixteen()),
    ] {
        let median = median_draw_nanos(&stored, &presentation, &view);
        let per_pixel = median / u128::from(PIXELS);
        let micros = median / 1_000;
        println!(
            "{name}: median {median} ns ({micros} us), {per_pixel} ns/pixel, {} pixels",
            u128::from(PIXELS)
        );
    }
}
