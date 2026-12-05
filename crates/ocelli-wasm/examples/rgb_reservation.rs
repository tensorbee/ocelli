//! F-246 AC10. Run the built Wasm export with true after linking this
//! example with an 8 MiB test-only memory limit. Run it with false after
//! building without the test limit to exercise the acceptance control.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    eprintln!("the RGB reservation fixture must run as WebAssembly");
    std::process::ExitCode::FAILURE
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use ocelli_render::{CpuRaster, RasterError};
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub fn verify_rgb_reservation(bounded: bool) -> Result<(), String> {
        let mut raster = CpuRaster::open(4.0, 4.0, 1.0).map_err(|error| error.to_string())?;
        raster
            .set_interpolation(1)
            .map_err(|error| error.to_string())?;
        raster
            .reserve_rgb_source(2, 2)
            .map_err(|error| error.to_string())?;
        let accepted_allocations = raster.allocations();
        let accepted_generation = raster.generation();
        let accepted_mode = raster.interpolation();

        let reservation = raster.reserve_rgb_source(1024, 1024);
        if bounded {
            if reservation != Err(RasterError::ScratchAllocation) {
                return Err(format!("unexpected reservation answer: {reservation:?}"));
            }
            if raster.allocations() != accepted_allocations
                || raster.generation() != accepted_generation
                || raster.interpolation() != accepted_mode
            {
                return Err("refused reservation changed the raster".to_owned());
            }
        } else {
            reservation.map_err(|error| error.to_string())?;
            if raster.allocations() != accepted_allocations + 1 {
                return Err("valid large reservation did not grow scratch once".to_owned());
            }
        }

        let before_retry = raster.allocations();
        raster
            .reserve_rgb_source(3, 3)
            .map_err(|error| error.to_string())?;
        if raster.allocations() != before_retry + u32::from(bounded) {
            return Err("valid retry had the wrong scratch allocation count".to_owned());
        }
        if raster.generation() != accepted_generation || raster.interpolation() != accepted_mode {
            return Err("valid reservation changed the generation or interpolation".to_owned());
        }
        Ok(())
    }
}
