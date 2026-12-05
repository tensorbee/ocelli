use super::contexts::{
    mr_context, sc_context, zc_context, zc_ll_lh, SubbandOrientation, CTX_SC_BASE, CTX_ZC_BASE,
};
use super::*;
use crate::jpeg_2000::mq_coder::{initial_contexts, MqDecoder, MqEncoder};

#[test]
fn sample_state_packs_independent_flags_into_one_byte() {
    assert_eq!(std::mem::size_of::<SampleState>(), 1);

    let mut state = SampleState::default();
    state.set_significant();
    state.mark_negative();
    state.set_visited();
    state.set_refined();
    state.clear_visited();

    assert!(state.is_significant());
    assert!(state.is_negative());
    assert!(!state.was_visited());
    assert!(state.was_refined());
}

fn enc_dec_roundtrip(samples: &[i32], w: usize, h: usize, orient: SubbandOrientation) {
    let enc = encode_code_block(samples, w, h, orient);
    let dec = decode_code_block(
        &enc.bytes,
        w,
        h,
        u32::from(enc.num_bit_planes),
        enc.num_passes,
        orient,
    )
    .expect("encoded code-block must decode");
    assert_eq!(dec.samples.len(), samples.len());
    for (i, (&orig, &decoded)) in samples.iter().zip(dec.samples.iter()).enumerate() {
        assert_eq!(
            decoded, orig,
            "sample[{i}] round-trip: expected {orig}, got {decoded}"
        );
    }
}

#[test]
fn ebcot_rejects_empty_body_with_declared_pass() {
    let err = decode_code_block(&[], 1, 1, 1, 1, SubbandOrientation::LlOrLh)
        .expect_err("a declared coding pass requires entropy bytes");
    assert!(format!("{err:#}").contains("empty code-block body"));
}

#[test]
fn ebcot_d41_fill_completes_declared_passes_identically() {
    // T.800 D.4.1: "the decoder shall extend the input bit stream to the
    // arithmetic coder with 0xFF bytes, as necessary, until all symbols have
    // been decoded", and C.3.4 feeds 1-bits once the synthesized end-of-data
    // marker is reached. A body cut to one byte therefore decodes to the same
    // samples as the same body with D.4.1's two appended 0xFF bytes, and to
    // the same samples with a 0xFF 0x90 pair whose second byte is a marker
    // code: the fill is the marker rule, not the appended bytes. The full
    // body still round-trips.
    let samples: Vec<i32> = (0..4096)
        .map(|index| ((index * 7919) % 65_535) - 32_768)
        .collect();
    let encoded = encode_code_block(&samples, 64, 64, SubbandOrientation::LlOrLh);
    let prefix = &encoded.bytes[..1];
    let decode = |body: &[u8]| {
        decode_code_block(
            body,
            64,
            64,
            u32::from(encoded.num_bit_planes),
            encoded.num_passes,
            SubbandOrientation::LlOrLh,
        )
        .expect("the declared passes complete under the D.4.1 fill")
        .samples
    };
    let one_byte = decode(prefix);
    let mut with_ff_ff = Vec::with_capacity(prefix.len() + 2);
    with_ff_ff.extend_from_slice(prefix);
    with_ff_ff.extend_from_slice(&[0xFF, 0xFF]);
    assert_eq!(one_byte, decode(&with_ff_ff));
    let mut with_ff_90 = with_ff_ff.clone();
    let last = with_ff_90.len() - 1;
    with_ff_90[last] = 0x90;
    assert_eq!(one_byte, decode(&with_ff_90));
    let full = decode_code_block(
        &encoded.bytes,
        64,
        64,
        u32::from(encoded.num_bit_planes),
        encoded.num_passes,
        SubbandOrientation::LlOrLh,
    )
    .expect("the full body must round-trip");
    assert_eq!(full.samples, samples);
}

#[test]
fn ebcot_all_zeros_round_trip() {
    enc_dec_roundtrip(&[0i32; 16], 4, 4, SubbandOrientation::LlOrLh);
}

#[test]
fn ebcot_uniform_positive_round_trip() {
    let samples = vec![50i32; 16];
    enc_dec_roundtrip(&samples, 4, 4, SubbandOrientation::LlOrLh);
}

#[test]
fn ebcot_gradient_round_trip() {
    let samples: Vec<i32> = (0..16).map(|i| i - 8).collect();
    enc_dec_roundtrip(&samples, 4, 4, SubbandOrientation::LlOrLh);
}

#[test]
fn ebcot_signed_mixed_round_trip() {
    let samples = vec![-128i32, -1, 0, 127];
    enc_dec_roundtrip(&samples, 2, 2, SubbandOrientation::LlOrLh);
}

#[test]
fn ebcot_signed_16_bit_extrema_round_trip() {
    let samples = [-32_768, -16_384, -1, 0, 1, 16_384, 32_767, 42];
    enc_dec_roundtrip(&samples, 4, 2, SubbandOrientation::LlOrLh);
}

#[test]
fn ebcot_1x1_nonzero_round_trip() {
    enc_dec_roundtrip(&[42i32], 1, 1, SubbandOrientation::LlOrLh);
}

/// Mirror of the encoder's symbol generation for a 1-row block, used to
/// drive the MQ pair directly and localise encoder/decoder divergence.
fn trace_encode_symbols(samples: &[i32], w: usize) -> Vec<(u32, usize)> {
    let h = 1usize;
    let n = w;
    let max_mag = samples
        .iter()
        .map(|sample| sample.unsigned_abs())
        .max()
        .expect("infallible: validated precondition");
    let num_bit_planes = u32::BITS - max_mag.leading_zeros();
    let mut state = vec![SampleState::default(); n];
    for i in 0..n {
        if samples[i] < 0 {
            state[i].mark_negative();
        }
    }
    let mut out = Vec::new();
    for bp in (0..num_bit_planes).rev() {
        // SPP
        for x in 0..w {
            let idx = x;
            if state[idx].is_significant() || state[idx].was_visited() {
                continue;
            }
            let (hh, vv, dd) = neighbour_sig_counts(&state, w, h, x, 0);
            if hh + vv + dd == 0 {
                continue;
            }
            state[idx].set_visited();
            let sig_bit = (samples[idx].unsigned_abs() >> bp) & 1;
            out.push((sig_bit, zc_context(SubbandOrientation::LlOrLh, hh, vv, dd)));
            if sig_bit == 1 {
                state[idx].set_significant();
                let (kh, kv) = sign_contributions(&state, w, h, x, 0);
                let (sc_ctx, xor_bit) = sc_context(kh, kv);
                out.push((u32::from(state[idx].is_negative()) ^ xor_bit, sc_ctx));
            }
        }
        // MRP
        for x in 0..w {
            let idx = x;
            if !state[idx].is_significant() || state[idx].was_visited() {
                continue;
            }
            let has = any_neighbour_sig(&state, w, h, x, 0);
            let ctx = mr_context(has, state[idx].was_refined());
            out.push(((samples[idx].unsigned_abs() >> bp) & 1, ctx));
            state[idx].set_refined();
        }
        // CUP (height 1 → no RLC)
        for x in 0..w {
            let idx = x;
            if state[idx].is_significant() || state[idx].was_visited() {
                continue;
            }
            let sig_bit = (samples[idx].unsigned_abs() >> bp) & 1;
            let (hh, vv, dd) = neighbour_sig_counts(&state, w, h, x, 0);
            out.push((sig_bit, zc_context(SubbandOrientation::LlOrLh, hh, vv, dd)));
            if sig_bit == 1 {
                state[idx].set_significant();
                let (kh, kv) = sign_contributions(&state, w, h, x, 0);
                let (sc_ctx, xor_bit) = sc_context(kh, kv);
                out.push((u32::from(state[idx].is_negative()) ^ xor_bit, sc_ctx));
            }
        }
        for s in &mut state {
            s.clear_visited();
        }
    }
    out
}

#[test]
fn ebcot_1x7_symbol_trace_round_trips_at_mq_level() {
    // Drive the MQ pair with the exact EBCOT symbol/context trace of the
    // failing 1×7 input; isolates MQ-level loss from EBCOT divergence.
    let trace = trace_encode_symbols(&[51i32, 90, 124, 50, 69, 68, 8], 7);
    let mut enc_ctxs = initial_contexts();
    let mut enc = MqEncoder::new();
    for &(sym, ctx) in &trace {
        enc.encode(sym, &mut enc_ctxs[ctx]);
    }
    let _ = enc.finish();
    // Every prefix of the trace must round-trip exactly at the MQ level:
    // FLUSH termination must be lossless for any truncation point.
    for len in 1..=trace.len() {
        let prefix = &trace[..len];
        let mut e_ctxs = initial_contexts();
        let mut e = MqEncoder::new();
        for &(sym, ctx) in prefix {
            e.encode(sym, &mut e_ctxs[ctx]);
        }
        let bytes = e.finish();
        let mut d_ctxs = initial_contexts();
        let mut d = MqDecoder::new(&bytes);
        for (i, &(expected, ctx)) in prefix.iter().enumerate() {
            let got = d.decode(&mut d_ctxs[ctx]);
            assert_eq!(
                got, expected,
                "prefix len {len}: symbol[{i}] ctx={ctx} bytes {bytes:02X?}"
            );
        }
    }
}

#[test]
fn ebcot_1x7_tail_refinement_shifted_round_trip() {
    // Same data ×2: errors should move with the tail if flush is lossy.
    enc_dec_roundtrip(
        &[102i32, 180, 248, 100, 138, 136, 16],
        7,
        1,
        SubbandOrientation::LlOrLh,
    );
}

#[test]
fn ebcot_1x7_tail_refinement_round_trip() {
    // Regression (proptest seed 3841344251786497144): the final-plane MRP
    // bits sit at the stream tail; a lossy MQ flush decoded LSB 0 → 1.
    enc_dec_roundtrip(
        &[51i32, 90, 124, 50, 69, 68, 8],
        7,
        1,
        SubbandOrientation::LlOrLh,
    );
}

#[test]
fn zc_ll_lh_context_two_horizontal_gives_8() {
    assert_eq!(zc_ll_lh(2, 0, 0), CTX_ZC_BASE + 8);
}

#[test]
fn zc_ll_lh_no_neighbours_gives_0() {
    assert_eq!(zc_ll_lh(0, 0, 0), CTX_ZC_BASE);
}

#[test]
fn sc_context_both_positive_gives_context_13() {
    let (ctx, xor) = sc_context(1, 1);
    assert_eq!(ctx, CTX_SC_BASE + 4); // absolute 13
    assert_eq!(xor, 0);
}

#[test]
fn sc_context_symmetric_xor_bit() {
    // (-1, -1) must equal (1, 1) with xor_bit flipped.
    let (ctx_pp, xor_pp) = sc_context(1, 1);
    let (ctx_nn, xor_nn) = sc_context(-1, -1);
    assert_eq!(ctx_pp, ctx_nn);
    assert_ne!(xor_pp, xor_nn);
}

#[test]
fn ebcot_cleanup_rlc_tail_tracks_its_own_plane() {
    // A coefficient made significant by the ZC tail after a run-length
    // position has its magnitude bit coded in that same cleanup pass; when
    // the declared passes end there, its per-coefficient plane is that plane,
    // not the default 0. Column 40 rows 0 to 3 are the run: row 2 is the run
    // position and row 3 the ZC tail, both with their magnitude bit at the
    // top plane 7 of an 8-plane block, and one declared pass covers exactly
    // that cleanup.
    let mut samples = vec![0i32; 64 * 64];
    samples[2 * 64 + 40] = 128;
    samples[3 * 64 + 40] = 128;
    let encoded = encode_code_block(&samples, 64, 64, SubbandOrientation::LlOrLh);
    let decoded = decode_code_block(
        &encoded.bytes,
        64,
        64,
        u32::from(encoded.num_bit_planes),
        1,
        SubbandOrientation::LlOrLh,
    )
    .expect("the single declared cleanup pass decodes from the full body");
    assert_eq!(decoded.samples[2 * 64 + 40], 128, "run position");
    assert_eq!(decoded.samples[3 * 64 + 40], 128, "ZC tail");
    let top_plane = u32::from(encoded.num_bit_planes) - 1;
    assert_eq!(
        decoded.lowest_bitplanes[2 * 64 + 40],
        top_plane,
        "run position plane"
    );
    assert_eq!(
        decoded.lowest_bitplanes[3 * 64 + 40],
        top_plane,
        "ZC tail plane"
    );
    // A zero sample that the same pass skipped carries no plane obligation.
    assert_eq!(decoded.lowest_bitplanes[0], 0);
}

#[test]
fn ebcot_31_plane_boundary_round_trips_extreme_magnitudes() {
    // T.800 E-6 with the u32 magnitude and i32 signed reconstruction
    // representation: 31 magnitude planes bound the largest possible
    // magnitude at 2^31 - 1, so the extreme signed values plus and minus
    // i32::MAX are representable and must round-trip exactly through the
    // published encoder and decoder. The hand-defined input values are the
    // boundary magnitudes themselves, positive and negative.
    let samples = [i32::MAX, -i32::MAX];
    let encoded = encode_code_block(&samples, 1, 2, SubbandOrientation::LlOrLh);
    assert_eq!(
        u32::from(encoded.num_bit_planes),
        31,
        "boundary plane count"
    );
    let decoded = decode_code_block(
        &encoded.bytes,
        1,
        2,
        u32::from(encoded.num_bit_planes),
        encoded.num_passes,
        SubbandOrientation::LlOrLh,
    )
    .expect("the 31-plane boundary block decodes");
    assert_eq!(decoded.samples, samples);
}

#[test]
fn ebcot_refuses_positive_pass_budgets_above_the_31_plane_domain() {
    // A positive-pass budget above MAX_MAGNITUDE_BIT_PLANES cannot
    // guarantee its magnitude fits u32 or its sign conversion fits i32, so
    // the decoder refuses with a named error before any shift or signed
    // conversion. 32 planes would already sign-lose a magnitude with bit 31
    // set; 37 is the oversized-QCD adapter reproducer's budget (guard 7,
    // exponent 31, T.800 E-1's M_b = G + eps_b - 1); 255 is the widest u8
    // field width the budget could be truncated to. A caught panic is a
    // failing outcome, not a refusal.
    for planes in [32_u32, 37, 255] {
        let err = decode_code_block(&[0xFF, 0xFF], 1, 1, planes, 1, SubbandOrientation::LlOrLh)
            .expect_err(&format!("{planes} magnitude planes must refuse"));
        let message = format!("{err:#}");
        assert!(
            message.contains("supported positive-pass coefficient domain is at most 31"),
            "{planes} planes: unexpected refusal {message}"
        );
    }
}

#[test]
fn ebcot_zero_pass_all_zero_shortcut_stays_accepted_for_any_nominal_budget() {
    // The zero-pass all-zero shortcut performs no coefficient shift and no
    // nonzero signed conversion, so a large nominal budget in a block with
    // no coding passes is accepted and decodes to all zeros.
    let decoded = decode_code_block(&[], 2, 1, 255, 0, SubbandOrientation::LlOrLh)
        .expect("a zero-pass block is the all-zero shortcut");
    assert_eq!(decoded.samples, [0_i32; 2]);
    assert_eq!(decoded.lowest_bitplanes, [255_u32; 2]);
}
