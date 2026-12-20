//! F-126. Topology is viewer policy. DICOM PS3.3 C.11.1 supplies modality units.
use ocelli_compute::{GrowError, Region, classify, grow_cpu};

#[test]
fn inclusive_modality_island() -> Result<(), GrowError> {
    // Stored 10, 11 and 30 with m=2, b=0 become 20, 22 and 60.
    let mut eligible = [9; 9];
    let values = [20., 22., 60., 60., 20., 60., 20., 60., 22.];
    let region = Region {
        size: [3, 3, 1],
        seed: [0, 0, 0],
    };
    let mut mask = [9; 9];
    for (upper, expected) in [
        (22., [1, 1, 0, 0, 1, 0, 0, 0, 0]),
        (21.99999999, [1, 0, 0, 0, 0, 0, 0, 0, 0]),
    ] {
        classify(&values, &[true; 9], &[0; 9], 1, [20., upper], &mut eligible)?;
        grow_cpu(region, &eligible, &mut mask, &mut [0; 9])?;
        assert_eq!(mask, expected);
    }
    Ok(())
}

#[test]
fn traverses_active_but_neither_padding_nor_foreign_labels() -> Result<(), GrowError> {
    let mut eligible = [9; 7];
    classify(
        &[0., -0., 0., 0., 0., 0., 0.],
        &[true, true, true, true, true, false, true],
        &[0, 42, 0, 1, 0, 0, 0],
        42,
        [0., 0.],
        &mut eligible,
    )?;
    assert_eq!(eligible, [1, 1, 1, 0, 1, 0, 1]);
    let mut mask = [9; 7];
    let padded = Region {
        size: [7, 1, 1],
        seed: [5, 0, 0],
    };
    assert!(matches!(
        grow_cpu(padded, &eligible, &mut mask, &mut [0; 7]),
        Err(GrowError::Seed)
    ));
    assert_eq!(mask, [9; 7]);
    for (x, expected) in [(0, [1, 1, 1, 0, 0, 0, 0]), (6, [0, 0, 0, 0, 0, 0, 1])] {
        grow_cpu(
            Region {
                size: [7, 1, 1],
                seed: [x, 0, 0],
            },
            &eligible,
            &mut mask,
            &mut [0; 7],
        )?;
        assert_eq!(mask, expected);
    }
    Ok(())
}

#[test]
fn only_faces_connect() -> Result<(), GrowError> {
    // Seed 2 connects down one plane to 8, then left to 7.
    // 3 would require row wrap. 6 must be blocked to separate 3.
    let allowed = [0, 0, 1, 1, 0, 0, 0, 1, 1, 0, 0, 0];
    let mut mask = [0; 12];
    grow_cpu(
        Region {
            size: [3, 2, 2],
            seed: [2, 0, 0],
        },
        &allowed,
        &mut mask,
        &mut [0; 12],
    )?;
    assert_eq!(mask, [0, 0, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0]);
    Ok(())
}

#[test]
fn last_row_does_not_wrap_to_next_plane() -> Result<(), GrowError> {
    let allowed = [0, 0, 1, 0, 1, 0, 0, 0];
    let mut mask = [9; 8];
    for (seed, expected) in [
        ([0, 0, 1], [0, 0, 0, 0, 1, 0, 0, 0]),
        ([0, 1, 0], [0, 0, 1, 0, 0, 0, 0, 0]),
    ] {
        grow_cpu(
            Region { size: [2; 3], seed },
            &allowed,
            &mut mask,
            &mut [0; 8],
        )?;
        assert_eq!(mask, expected);
    }
    Ok(())
}

#[test]
fn refusals_preserve_output() -> Result<(), GrowError> {
    let mut dst = [7];
    for (sample, range, label) in [
        (0., [1., 0.], 1),
        (f64::INFINITY, [0., 1.], 1),
        (0., [0., f64::NAN], 1),
        (0., [0., 1.], 0),
    ] {
        assert!(classify(&[sample], &[true], &[0], label, range, &mut dst).is_err());
    }
    assert!(classify(&[1.], &[], &[0], 1, [0., 1.], &mut dst).is_err());
    let good = Region {
        size: [1; 3],
        seed: [0; 3],
    };
    for bad in [
        Region {
            size: [0, 1, 1],
            ..good
        },
        Region {
            size: [u32::MAX, 2, 1],
            ..good
        },
        Region {
            seed: [0, 1, 0],
            ..good
        },
        Region {
            size: [2, 1, 1],
            ..good
        },
    ] {
        assert!(grow_cpu(bad, &[1], &mut dst, &mut [0]).is_err());
    }
    assert!(grow_cpu(good, &[1], &mut dst, &mut []).is_err());
    assert!(grow_cpu(good, &[0], &mut dst, &mut [0]).is_err());
    assert_eq!(dst, [7]);
    grow_cpu(good, &[1], &mut dst, &mut [0])?;
    assert_eq!(dst, [1]);
    Ok(())
}
