//! PS3.3 C.11.2.1.2 LINEAR at 128/256 is identity on these bytes.
//! Neighbour weights and boundary substitution are S58 viewer policy.
use ocelli_compute::{Filter, FilterError, FilterKind::*, filter_cpu};

#[test]
fn impulse_constant_and_ramp() -> Result<(), FilterError> {
    let impulse = [0, 0, 0, 0, 160, 0, 0, 0, 0];
    // Gaussian weights 1/16, 2/16, 4/16. Each Sobel L1 response
    // away from the centre is 2*160/4. Sharpen clips 320-40.
    for (kind, expected) in [
        (Denoise, [0; 9]),
        (Smooth, [10, 20, 10, 20, 40, 20, 10, 20, 10]),
        (Sharpen, [0, 0, 0, 0, 255, 0, 0, 0, 0]),
        (Gradient, [80, 80, 80, 80, 0, 80, 80, 80, 80]),
    ] {
        let f = Filter::new(kind, 100)?;
        let mut out = [999; 9];
        filter_cpu([3, 3], &impulse, &mut out, f)?;
        assert_eq!(out, expected);
        filter_cpu([3, 3], &[80; 9], &mut out, f)?;
        assert_eq!(out, if kind == Gradient { [0; 9] } else { [80; 9] });
        filter_cpu([3, 3], &[0, 40, 80, 0, 40, 80, 0, 40, 80], &mut out, f)?;
        // Interior slope 40 per column gives 8*40/4.
        assert_eq!(out[4], if kind == Gradient { 80 } else { 40 });
        let mut one = [0];
        filter_cpu([1, 1], &[80], &mut one, f)?;
        assert_eq!(one, [if kind == Gradient { 0 } else { 80 }]);
    }
    Ok(())
}

#[test]
fn median_rank_unclipped_sharpen_and_sobel_saturation() -> Result<(), FilterError> {
    let mut out = [0; 9];
    // Padding is excluded (PS3.3 C.7.5.1.1.2). The centre sees
    // 20,30,40,50,60,70,80,200,200. Three quarters 60 plus one quarter 200.
    filter_cpu(
        [3, 3],
        &[20, 30, 40, 50, 200, 60, 70, 80, 511],
        &mut out,
        Filter::new(Denoise, 75)?,
    )?;
    assert_eq!(out, [20, 30, 40, 50, 95, 60, 70, 80, 255]);
    // 2 * 64 - 64 * 4 / 16 = 112, away from either clip limit.
    filter_cpu(
        [3, 3],
        &[0, 0, 0, 0, 64, 0, 0, 0, 0],
        &mut out,
        Filter::new(Sharpen, 100)?,
    )?;
    assert_eq!(out, [0, 0, 0, 0, 112, 0, 0, 0, 0]);
    // The centre has two responses of 765. A lone diagonal gives
    // two responses of 255, rounding 127.5 up to 128.
    filter_cpu(
        [3, 3],
        &[255, 255, 0, 255, 0, 0, 0, 0, 0],
        &mut out,
        Filter::new(Gradient, 100)?,
    )?;
    assert_eq!(out, [128, 255, 128, 255, 255, 128, 128, 128, 0]);
    Ok(())
}

#[test]
fn exclusions_edges_and_rounding() -> Result<(), FilterError> {
    let f = Filter::new(Smooth, 100)?;
    let mut out = [99; 6];
    // C.7.5.1.1.2 padding 255. Top right impulse cannot reach
    // bottom left. Five weights leave its corner, so 11/16 remain.
    filter_cpu([3, 2], &[0, 0, 160, 0, 0, 0], &mut out, f)?;
    assert_eq!(out, [0, 20, 110, 0, 10, 20]);
    filter_cpu([3, 2], &[0, 0, 511, 0, 0, 0], &mut out, f)?;
    assert_eq!(out, [0, 0, 255, 0, 0, 0]);
    // At bottom middle, 4*2/16 rounds up to 1 and blending 1 at 50% also rounds up.
    filter_cpu(
        [3, 2],
        &[0, 4, 0, 0, 0, 0],
        &mut out,
        Filter::new(Smooth, 50)?,
    )?;
    // The top middle keeps weights 4+4 (missing top row), so 4 blurs to 2 and blends to 3.
    assert_eq!(out, [1, 3, 1, 0, 1, 0]);
    Ok(())
}

#[test]
fn invalid_layout_preserves_output() -> Result<(), FilterError> {
    let mut out = [99; 2];
    let f = Filter::new(Denoise, 25)?;
    for size in [[0, 1], [u32::MAX, 2], [1, 1]] {
        assert!(filter_cpu(size, &[1, 2], &mut out, f).is_err());
    }
    assert!(Filter::new(Sharpen, 30).is_err());
    assert!(filter_cpu([2, 1], &[1, 512], &mut out, f).is_err());
    assert_eq!(out, [99; 2]);
    filter_cpu([2, 1], &[1, 2], &mut out, f)?;
    assert_eq!(out, [1, 2]);
    Ok(())
}
