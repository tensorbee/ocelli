//! F-241 converted RGB is windowed before the existing byte sink.
use ocelli_pixel::{ColourWindow, Rgb};
use ocelli_render::{RasterError, converted_rgb_bytes_into};

#[test]
fn converted_window_uses_raw_overshoot_and_preserves_input() -> Result<(), String> {
    // PS3.3 C.11.2 LINEAR: c=300,w=128 maps x=300 to
    // ((300-299.5)/127+0.5)*255 =128.503937, rounded129.
    // Clipping raw300 to255 first would map near38 and fails this control.
    let rgb = [Rgb {
        r: 300.0,
        g: -3.5,
        b: 0.0,
    }];
    let original = rgb;
    let window = ColourWindow::new(300.0, 128.0, false).map_err(|e| format!("{e:?}"))?;
    let mut out = [77; 3];
    let mut scratch = Vec::new();
    converted_rgb_bytes_into(&window, &rgb, 1, &mut scratch, &mut out)
        .map_err(|e| format!("{e:?}"))?;
    assert_eq!(out, [129, 0, 0]);
    assert_eq!(rgb, original);
    let invert = ColourWindow::new(300.0, 128.0, true).map_err(|e| format!("{e:?}"))?;
    converted_rgb_bytes_into(&invert, &rgb, 1, &mut scratch, &mut out)
        .map_err(|e| format!("{e:?}"))?;
    assert_eq!(out, [126, 255, 255]);
    assert_eq!(rgb, original);
    Ok(())
}

#[test]
fn converted_refusals_never_write_sentinel_output() -> Result<(), String> {
    let window = ColourWindow::new(128.0, 256.0, false).map_err(|e| format!("{e:?}"))?;
    let mut scratch = Vec::new();
    let mut out = [77; 6];
    for columns in [0, 3] {
        assert_eq!(
            converted_rgb_bytes_into(&window, &[Rgb::BLACK; 2], columns, &mut scratch, &mut out),
            Err(RasterError::Extent)
        );
        assert_eq!(out, [77; 6]);
    }
    assert_eq!(
        converted_rgb_bytes_into(&window, &[Rgb::BLACK; 1], 1, &mut scratch, &mut out),
        Err(RasterError::OutputLength)
    );
    assert_eq!(out, [77; 6]);
    for nonfinite in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let rgb = [
            Rgb::BLACK,
            Rgb {
                r: 3.0,
                g: nonfinite,
                b: 6.0,
            },
        ];
        assert_eq!(
            converted_rgb_bytes_into(&window, &rgb, 2, &mut scratch, &mut out),
            Err(RasterError::Unavailable)
        );
        assert_eq!(out, [77; 6]);
    }
    assert_eq!(
        converted_rgb_bytes_into(&window, &[], 1, &mut scratch, &mut []),
        Err(RasterError::Extent)
    );
    Ok(())
}
