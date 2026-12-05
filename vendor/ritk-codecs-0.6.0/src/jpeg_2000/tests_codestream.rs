use super::*;

fn siz_body(
    image_size: (u32, u32),
    image_origin: (u32, u32),
    tile_size: (u32, u32),
    tile_origin: (u32, u32),
    component: (u8, u8, u8),
) -> Vec<u8> {
    let mut body = Vec::with_capacity(39);
    body.extend_from_slice(&0u16.to_be_bytes());
    for value in [
        image_size.0,
        image_size.1,
        image_origin.0,
        image_origin.1,
        tile_size.0,
        tile_size.1,
        tile_origin.0,
        tile_origin.1,
    ] {
        body.extend_from_slice(&value.to_be_bytes());
    }
    body.extend_from_slice(&1u16.to_be_bytes());
    body.extend_from_slice(&[component.0, component.1, component.2]);
    body
}

fn sot_segment(isot: u16, psot: u32, tpsot: u8) -> [u8; 12] {
    let mut segment = [0u8; 12];
    segment[0..2].copy_from_slice(&marker::SOT.to_be_bytes());
    segment[2..4].copy_from_slice(&10u16.to_be_bytes());
    segment[4..6].copy_from_slice(&isot.to_be_bytes());
    segment[6..10].copy_from_slice(&psot.to_be_bytes());
    segment[10] = tpsot;
    segment
}

#[test]
fn cursor_segment_body_round_trips_length() {
    let data: &[u8] = &[0xFF, 0x52, 0x00, 0x05, 0xAA, 0xBB, 0xCC];
    let mut cur = Cursor::new(data);
    let _m = cur.read_u16().expect("infallible: validated precondition"); // consume marker
    let body = cur
        .read_segment_body()
        .expect("infallible: validated precondition");
    assert_eq!(body, &[0xAA, 0xBB, 0xCC]);
    assert_eq!(cur.pos(), 7);
}

#[test]
fn component_spec_precision_and_signed() {
    let c = ComponentSpec {
        ssiz: 0x87,
        xr_siz: 1,
        yr_siz: 1,
    };
    assert_eq!(c.precision(), 8);
    assert!(c.is_signed());
    let u = ComponentSpec {
        ssiz: 0x07,
        xr_siz: 1,
        yr_siz: 1,
    };
    assert_eq!(u.precision(), 8);
    assert!(!u.is_signed());
}

#[test]
fn tile_bounds_intersect_the_image_area() {
    let siz = parse_siz(&siz_body((20, 16), (10, 6), (12, 8), (0, 0), (7, 1, 1)))
        .expect("T.800 B.3 geometry must parse");

    assert_eq!(siz.num_tiles().unwrap(), 4);
    assert_eq!(
        siz.tile_bounds(0).unwrap(),
        TileBounds {
            x0: 0,
            y0: 0,
            width: 2,
            height: 2,
        }
    );
    assert_eq!(
        siz.tile_bounds(3).unwrap(),
        TileBounds {
            x0: 2,
            y0: 2,
            width: 8,
            height: 8,
        }
    );
}

#[test]
fn siz_rejects_tile_origin_beyond_image_origin() {
    let err = parse_siz(&siz_body((20, 16), (10, 6), (12, 8), (11, 0), (7, 1, 1)))
        .expect_err("T.800 B-3 violation must fail");

    assert!(
        err.to_string().contains("must not exceed image origin"),
        "got: {err:#}"
    );
}

#[test]
fn siz_rejects_first_tile_that_misses_the_image() {
    let err = parse_siz(&siz_body((20, 16), (10, 6), (10, 6), (0, 0), (7, 1, 1)))
        .expect_err("T.800 B-4 violation must fail");

    assert!(
        err.to_string()
            .contains("does not intersect the image origin"),
        "got: {err:#}"
    );
}

#[test]
fn siz_rejects_zero_component_sampling() {
    let err = parse_siz(&siz_body((8, 8), (0, 0), (8, 8), (0, 0), (7, 0, 1)))
        .expect_err("zero XRsiz must fail");

    assert!(
        err.to_string().contains("must be in 1..=255"),
        "got: {err:#}"
    );
}

#[test]
fn siz_rejects_tile_grid_outside_sot_index_range() {
    let err = parse_siz(&siz_body((65_536, 1), (0, 0), (1, 1), (0, 0), (7, 1, 1)))
        .expect_err("65,536 tiles cannot be indexed by Isot");

    assert!(
        err.to_string().contains("65535-tile SOT index range"),
        "got: {err:#}"
    );
}

#[test]
fn tile_bounds_reject_out_of_range_sot_index() {
    let siz = parse_siz(&siz_body((8, 8), (0, 0), (8, 8), (0, 0), (7, 1, 1)))
        .expect("single-tile geometry must parse");

    let err = siz.tile_bounds(1).expect_err("tile index 1 must fail");
    assert!(err.to_string().contains("Isot=1"), "got: {err:#}");
    assert!(err.to_string().contains("outside 0..0"), "got: {err:#}");
}

#[test]
fn sot_rejects_reserved_or_too_short_fields() {
    for (segment, expected) in [
        (sot_segment(u16::MAX, 14, 0), "Isot=65535 is reserved"),
        (sot_segment(0, 13, 0), "Psot=13 is invalid"),
        (sot_segment(0, 14, u8::MAX), "TPsot=255 is reserved"),
    ] {
        let err = parse_sot(&segment, 0).expect_err("invalid SOT field must fail");
        assert!(err.to_string().contains(expected), "got: {err:#}");
    }
}

#[test]
fn expanded_pairs_one_level_table() {
    // T.800 E-5 with Table F.1 at N_L = 1: every band derives eps_o, so the
    // one-level table cannot distinguish the E-5 sign (round-2 N3's basis).
    let qcd = QcdMarker {
        sqcd: (2 << 5) | 1,
        step_sizes: vec![crate::jpeg_2000::quantization::pack_spqcd(17, 36)],
    };
    assert_eq!(
        qcd.expanded_pairs(1).expect("one level expands"),
        vec![(17, 36), (17, 36), (17, 36), (17, 36)]
    );
}

#[test]
fn expanded_pairs_five_level_table_rejects_the_backwards_sign() {
    // E-5 at eps_o = 22, N_L = 5: the LL band and the three level-5 bands
    // carry 22, then 21, 20, 19 and 18 three times each. The backwards sign
    // eps_o + N_L - n_b would yield 22, 22, 23, 24, 25 and 26, so this table
    // is what rejects it (round-2 N3).
    let qcd = QcdMarker {
        sqcd: (2 << 5) | 1,
        step_sizes: vec![crate::jpeg_2000::quantization::pack_spqcd(22, 1824)],
    };
    assert_eq!(
        qcd.expanded_pairs(5).expect("five levels expand"),
        vec![
            (22, 1824),
            (22, 1824),
            (22, 1824),
            (22, 1824),
            (21, 1824),
            (21, 1824),
            (21, 1824),
            (20, 1824),
            (20, 1824),
            (20, 1824),
            (19, 1824),
            (19, 1824),
            (19, 1824),
            (18, 1824),
            (18, 1824),
            (18, 1824),
        ]
    );
}

#[test]
fn expanded_pairs_style_zero_and_two_carry_their_own_entries() {
    // Style 0 carries 1-byte exponents with mantissa 0; style 2 carries the
    // per-band pairs as encoded. Both refuse an entry count that cannot
    // match the subband count.
    let zero = QcdMarker {
        sqcd: 2 << 5,
        step_sizes: vec![8 << 3, 9 << 3, 9 << 3, 10 << 3],
    };
    assert_eq!(
        zero.expanded_pairs(1).expect("style 0 expands"),
        vec![(8, 0), (9, 0), (9, 0), (10, 0)]
    );
    let mut wrong_count = zero.clone();
    wrong_count.step_sizes.push(8 << 3);
    assert!(wrong_count.expanded_pairs(1).is_err());

    let two = QcdMarker {
        sqcd: (2 << 5) | 2,
        step_sizes: vec![crate::jpeg_2000::quantization::pack_spqcd(8, 5)],
    };
    assert_eq!(
        two.expanded_pairs(0).expect("style 2 expands"),
        vec![(8, 5)]
    );
}

#[test]
fn expanded_pairs_refuses_an_exponent_underflow() {
    // A hostile eps_o below the ladder's subtraction refuses instead of
    // wrapping the unsigned exponent (AC10).
    let qcd = QcdMarker {
        sqcd: (2 << 5) | 1,
        step_sizes: vec![crate::jpeg_2000::quantization::pack_spqcd(1, 0)],
    };
    let error = qcd
        .expanded_pairs(5)
        .expect_err("eps_o 1 cannot fund a five-level ladder");
    assert!(
        format!("{error:#}").contains("underflows"),
        "got: {error:#}"
    );
}

#[test]
fn cod_refuses_decomposition_levels_above_the_field_maximum() {
    // T.800 (06/2019) Table A.15 bounds the SPcod decomposition-level
    // field at 32. A larger field refuses in the marker parser, before
    // any subband layout, precinct or wavelet geometry derives a power
    // of two from it, with a named bounded refusal rather than a shift
    // panic. This is a field-range refusal, not a claim to detect every
    // malformed codestream.
    fn cod_body(num_decomp_levels: u8) -> Vec<u8> {
        // Scod, progression order, num layers, MCT, numdecomp, xcb, ycb,
        // code-block style, wavelet: the ten body bytes of A.6.1.
        vec![0, 0, 0, 1, 0, num_decomp_levels, 4, 4, 0, 1]
    }
    for levels in [33_u8, 64, 255] {
        let error = parse_cod(&cod_body(levels))
            .expect_err(&format!("{levels} decomposition levels must refuse"));
        let message = format!("{error:#}");
        assert!(
            message.contains("the field maximum is 32"),
            "{levels} levels: unexpected refusal {message}"
        );
    }
    parse_cod(&cod_body(0)).expect("zero decomposition levels parse");
    parse_cod(&cod_body(32)).expect("the field maximum of 32 parses");
}
