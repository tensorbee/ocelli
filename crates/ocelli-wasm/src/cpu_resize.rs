//! Fixed scalar preview for CPU canvas resize admission, without a session.

use std::cell::RefCell;

use ocelli_render::device_extent;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;

use crate::session::rgba_len;

thread_local! {
    // No per-call owner. The record stays at one module-lifetime address.
    static PREVIEW: RefCell<[u8; 8]> = const { RefCell::new([0; 8]) };
}

fn preview_record(css_width: f64, css_height: f64, dpr: f64) -> Result<[u8; 8], String> {
    let (width, height) =
        device_extent(css_width, css_height, dpr).map_err(|error| error.to_string())?;
    // Exactly Session's existing checked allocation arithmetic, without the
    // allocation or any new bulk/frame budget cutoff.
    rgba_len([width, height]).map_err(|error| error.to_string())?;
    let mut record = [0; 8];
    record[..4].copy_from_slice(&width.to_le_bytes());
    record[4..].copy_from_slice(&height.to_le_bytes());
    Ok(record)
}

/// Preview the native future extent without accessing canvas/session state.
///
/// The caller copies exactly eight bytes before another native call. An
/// error returns no pointer, so an older successful record is never a result.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = previewCpuCanvasResize))]
pub fn preview_cpu_canvas_resize(css_width: f64, css_height: f64, dpr: f64) -> Result<u32, String> {
    let next = preview_record(css_width, css_height, dpr)?;
    PREVIEW.with(|slot| {
        let mut record = slot
            .try_borrow_mut()
            .map_err(|_| "cpu resize preview record is busy".to_owned())?;
        let pointer = u32::try_from(record.as_ptr().addr())
            .ok()
            .filter(|pointer| *pointer != 0)
            .ok_or_else(|| "cpu resize preview record address is outside wasm32".to_owned())?;
        *record = next;
        Ok(pointer)
    })
}

#[cfg(test)]
mod tests {
    use super::{PREVIEW, preview_cpu_canvas_resize, preview_record};

    #[test]
    fn cpu_resize_preview_uses_native_rounding_floor_and_little_endian_axes() {
        // Native device_extent rounds half away from zero, not truncation.
        assert_eq!(
            preview_record(2.25, 3.75, 2.0),
            Ok([5, 0, 0, 0, 8, 0, 0, 0])
        );
        assert_eq!(preview_record(0.1, 0.2, 1.0), Ok([1, 0, 0, 0, 1, 0, 0, 0]));
        assert_eq!(
            preview_record(400.0, 300.0, 2.0),
            Ok([32, 3, 0, 0, 88, 2, 0, 0])
        );
        // Preserve the native raw axis semantics. The future caller admits
        // positive CSS/device geometry before mutating its canvas.
        assert_eq!(preview_record(-1.0, 0.0, 1.0), Ok([0; 8]));
    }

    #[test]
    fn cpu_resize_preview_refuses_native_inputs_and_checked_byte_overflow_then_retries() {
        for (width, height, dpr) in [
            (f64::NAN, 1.0, 1.0),
            (1.0, f64::INFINITY, 1.0),
            (1.0, 1.0, 0.0),
            (1.0, 1.0, -1.0),
            (1.0, 1.0, 1e-300),
            (f64::MAX, f64::MAX, 1.0),
        ] {
            assert!(preview_record(width, height, dpr).is_err());
        }
        assert_eq!(preview_record(3.0, 2.0, 1.0), Ok([3, 0, 0, 0, 2, 0, 0, 0]));
    }

    #[test]
    fn cpu_resize_preview_does_not_add_a_bulk_byte_limit_or_allocate_a_bitmap() {
        // Four times16_777_217 exceeds the64 MiB bulk budget but fits usize
        // on both targets. Only the eight-byte extent is produced here.
        assert_eq!(
            preview_record(16_777_217.0, 1.0, 1.0),
            Ok([1, 0, 0, 1, 1, 0, 0, 0])
        );
    }

    #[test]
    fn cpu_resize_preview_busy_borrow_refuses_without_panicking_or_writing() {
        PREVIEW.with(|slot| {
            let kept = slot.borrow();
            assert_eq!(
                preview_cpu_canvas_resize(3.0, 2.0, 1.0),
                Err("cpu resize preview record is busy".to_owned())
            );
            assert_eq!(*kept, [0; 8]);
        });
    }
}
