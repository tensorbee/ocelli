//! AC2 of the F-242 plan: VLC decode and scan, Rec. ITU-T H.262 (02/2000)
//! Annex B and 7.3, against hand-assembled bitstreams.
//!
//! Every bit string below is assembled from the printed table rows of the
//! 02/2000 edition transcribed in `docs/lld/codecs.md`'s F-242 section, with
//! the row cited beside the bits, and every expected coefficient is worked
//! by hand in the comment above its assertion from the rules of 7.2.1,
//! 7.2.2 and 7.3. No expected value comes from running the code.
//!
//! The one-macroblock streams hold exactly the fields this slice decodes:
//! macroblock_address_increment, macroblock_type and the six blocks, laid
//! out in the order the macroblock layer of clause 6 will read them. The
//! fields between them that later slices decode, such as the
//! quantiser_scale_code a quant flag requires, are absent, so the tests
//! decode each element with its own decoder rather than through a
//! macroblock parser this slice does not carry.

use ocelli_codec::video::VideoError;
use ocelli_codec::video::mpeg2::vlc::{
    DcPredictors, MacroblockAddress, MacroblockType, PictureCodingType, Vlc, decode_block,
    decode_coded_block_pattern, decode_dmvector, decode_macroblock_address_increment,
    decode_macroblock_type, decode_motion_code,
};

/// Appends a bit string of 0 and 1, spaces allowed for the printed
/// grouping of a table row, most significant bit first.
fn push(bits: &mut Vec<bool>, pattern: &str) {
    assert!(
        pattern
            .chars()
            .all(|character| matches!(character, '0' | '1' | ' ')),
        "a bit string holds only 0, 1 and spaces: {pattern}"
    );
    for character in pattern.chars() {
        match character {
            '0' => bits.push(false),
            '1' => bits.push(true),
            _ => {}
        }
    }
}

/// Packs the bits into bytes, zero padded to a byte boundary as the coded
/// data of a slice is.
fn pack(bits: &[bool]) -> Vec<u8> {
    bits.chunks(8)
        .map(|chunk| {
            let mut byte = 0u8;
            for (position, &bit) in chunk.iter().enumerate() {
                byte |= u8::from(bit) << (7 - position);
            }
            byte
        })
        .collect()
}

/// Packs a bit string into bytes, zero padded to a byte boundary as the
/// coded data of a slice is.
fn packed(pattern: &str) -> Vec<u8> {
    let mut bits = Vec::new();
    push(&mut bits, pattern);
    pack(&bits)
}

/// Decodes one block from a bit string with the picture parameters of the
/// call, 7.2.1 and 7.2.2.
fn block(
    pattern: &str,
    intra: bool,
    intra_vlc_format: bool,
    cc: usize,
    predictors: &mut DcPredictors,
    intra_dc_precision: u32,
    alternate_scan: bool,
) -> Result<[i32; 64], VideoError> {
    let bytes = packed(pattern);
    let mut vlc = Vlc::new(&bytes);
    decode_block(
        &mut vlc,
        intra,
        intra_vlc_format,
        cc,
        predictors,
        intra_dc_precision,
        alternate_scan,
    )
}

/// The coefficients of the one-macroblock stream under Table B.14,
/// `intra_vlc_format` 0, worked by hand.
///
/// Macroblock layer, clause 6:
///   '1'      Table B.1, macroblock_address_increment 1.
///   '1'      Table B.2 row 1, macroblock_type Intra, no quant flag.
/// Block 0, cc 0:
///   '101'    Table B.12 row 4, dct_dc_size_luminance 3.
///   '011'    dct_dc_differential 3. half_range is 2^(3-1) = 4 and 3 is
///            below it, so 7.2.1 gives dct_diff = (3 + 1) - 2 * 4 = -4.
///            The predictor was reset to 128 by Table 7-2 for
///            intra_dc_precision 0, so QFS[0] = 128 - 4 = 124.
///   '11' '1' Table B.14 '11 s', run 0 level 1, s 1, so level -1 at n 1.
///   '10'     Table B.14 End of Block, Note 2.
/// Blocks 1 to 3, cc 0: '100' is Table B.12 row 1, size 0, so dct_diff is 0
/// and the DC is the predictor: 124, 124, 124. Each closes with '10'.
/// Block 4, cc 1: '01' is Table B.13 row 2, size 1, and the differential
/// '1' is 1, not below half_range 1, so dct_diff = 1 and QFS[0] = 128 + 1
/// = 129. Block 5, cc 2: '00' is Table B.13 row 1, size 0, so QFS[0] is
/// cc 2's own predictor, 128. Table 7-2 resets all three predictors to the
/// same 128 at intra_dc_precision 0, so a shared single predictor would
/// read 129 here, and the assertion of 128 rejects it.
#[test]
fn the_one_macroblock_stream_decodes_to_its_coefficients() -> Result<(), VideoError> {
    for alternate_scan in [false, true] {
        let bytes = packed("1 1 101 011 11 1 10 100 10 100 10 100 10 01 1 10 00 10");
        let mut vlc = Vlc::new(&bytes);
        assert_eq!(
            decode_macroblock_address_increment(&mut vlc)?,
            MacroblockAddress::Increment(1),
            "Table B.1, increment 1"
        );
        let macroblock_type = decode_macroblock_type(&mut vlc, PictureCodingType::Intra)?;
        assert!(macroblock_type.intra, "Table B.2 row 1, Intra");
        assert!(
            !macroblock_type.quant,
            "Table B.2 row 1 carries no quant flag"
        );
        let mut predictors = DcPredictors::new(0)?;
        for (cc, dc) in [(0, 124), (0, 124), (0, 124), (0, 124), (1, 129), (2, 128)] {
            let qf = decode_block(
                &mut vlc,
                true,
                false,
                cc,
                &mut predictors,
                0,
                alternate_scan,
            )?;
            assert_eq!(qf[0], dc, "the block of cc {cc}");
        }
    }
    // Block 0's coefficient under both scans, worked by hand. Zigzag, 7.3
    // Figure 7-2: QF[0][0] = QFS[scan[0][0][0]] = QFS[0] = 124 and
    // QF[0][1] = QFS[scan[0][0][1]] = QFS[1] = -1. Alternate, Figure 7-3:
    // QF[1][0] = QFS[scan[1][1][0]] = QFS[1] = -1. A decoder that ignored
    // the alternate scan puts -1 at QF[0][1] in both.
    let mut predictors = DcPredictors::new(0)?;
    let qf = block("101 011 11 1 10", true, false, 0, &mut predictors, 0, false)?;
    assert_eq!(qf[0], 124, "QF[0][0]");
    assert_eq!(qf[1], -1, "QF[0][1] holds QFS[1] under the zigzag scan");
    let mut predictors = DcPredictors::new(0)?;
    let qf = block("101 011 11 1 10", true, false, 0, &mut predictors, 0, true)?;
    assert_eq!(qf[0], 124, "QF[0][0]");
    assert_eq!(qf[8], -1, "QF[1][0] holds QFS[1] under the alternate scan");
    assert_eq!(
        qf[1], 0,
        "QF[0][1] is zero under the alternate scan: QFS[scan[1][0][1]] is QFS[4]"
    );
    Ok(())
}

/// The same macroblock assembled from Table B.15 rows for
/// `intra_vlc_format` 1, Table 7-3. The DC size table is B.12 either way.
/// Block 0's coefficient: '10 s' is Table B.15's run 0 level 1, s 1, so
/// level -1 at n 1, and '0110' is Table B.15's End of Block. The first
/// chrominance blocks reconstruct 129 and 128 for the same reason the
/// Table B.14 stream does.
#[test]
fn the_same_macroblock_decodes_under_table_b15() -> Result<(), VideoError> {
    let bytes = packed("1 1 101 011 10 1 0110 100 0110 100 0110 100 0110 01 1 0110 00 0110");
    let mut vlc = Vlc::new(&bytes);
    assert_eq!(
        decode_macroblock_address_increment(&mut vlc)?,
        MacroblockAddress::Increment(1),
        "Table B.1, increment 1"
    );
    assert!(
        decode_macroblock_type(&mut vlc, PictureCodingType::Intra)?.intra,
        "Table B.2 row 1, Intra"
    );
    let mut predictors = DcPredictors::new(0)?;
    for (cc, dc) in [(0, 124), (0, 124), (0, 124), (0, 124), (1, 129), (2, 128)] {
        let qf = decode_block(&mut vlc, true, true, cc, &mut predictors, 0, false)?;
        assert_eq!(qf[0], dc, "the block of cc {cc}");
    }
    // Block 0's coefficient: QF[0][1] = QFS[1] = -1 under the zigzag scan.
    let mut predictors = DcPredictors::new(0)?;
    let qf = block(
        "101 011 10 1 0110",
        true,
        true,
        0,
        &mut predictors,
        0,
        false,
    )?;
    assert_eq!(qf[0], 124, "QF[0][0]");
    assert_eq!(qf[1], -1, "QF[0][1] holds QFS[1]");
    Ok(())
}

/// Table B.15 read for Table B.14 is rejected twice over.
///
/// A B.14 stream read under `intra_vlc_format` 1: '000000011101' is
/// Table B.14's run 0 level 8, and no Table B.15 row shares those bits, a
/// prefix of them, or an extension of them out to the sixteen bits that
/// bound a coefficient code, so the read refuses by name.
///
/// A B.15 stream read under `intra_vlc_format` 0: '10 s' is Table B.15's
/// run 0 level 1, but Table B.14 reads '10' as its End of Block, so the
/// coefficient vanishes and the sign bit is left unread. The assertions
/// name both wrong implementations.
#[test]
fn table_b15_read_for_b14_is_rejected() -> Result<(), VideoError> {
    // The B.14 stream: DC 124 as in the macroblock tests, then
    // '000000011101' with s 0, run 0 level 8, then End of Block.
    let mut predictors = DcPredictors::new(0)?;
    let qf = block(
        "101 011 000000011101 0 10",
        true,
        false,
        0,
        &mut predictors,
        0,
        false,
    )?;
    assert_eq!(qf[0], 124, "QF[0][0]");
    // QFS[1] = 8, and scan[0][0][1] is 1.
    assert_eq!(qf[1], 8, "QF[0][1] holds QFS[1] under the zigzag scan");

    // The same bits under Table B.15 refuse by name.
    let bytes = packed("101 011 000000011101 0 10");
    let mut vlc = Vlc::new(&bytes);
    let mut predictors = DcPredictors::new(0)?;
    let decoded = decode_block(&mut vlc, true, true, 0, &mut predictors, 0, false);
    assert!(
        matches!(
            decoded,
            Err(VideoError::Malformed { reason, .. })
                if reason == "a DCT coefficient code no table holds"
        ),
        "a B.14 stream read as B.15 is refused by name, got {decoded:?}"
    );

    // The B.15 stream read as B.14 loses its coefficient to End of Block
    // and leaves the sign bit unread.
    let mut predictors = DcPredictors::new(0)?;
    let qf = block(
        "101 011 10 1 0110",
        true,
        false,
        0,
        &mut predictors,
        0,
        false,
    )?;
    assert_eq!(qf[0], 124, "QF[0][0]");
    assert_eq!(
        qf[1], 0,
        "QFS[1] is 0: B.14 read the bits '10' as End of Block"
    );
    Ok(())
}

/// The escape of 7.2.2.3, printed p. 64, places its signed_level through
/// Table B.16.
///
/// Block: '100' is Table B.12 row 1, size 0, so QFS[0] = 128. '0000 01' is
/// the Escape VLC. The run field is 000011, run 3, and the signed_level
/// field is 1111 1111 1011, which is above 1000 0000 0000, so Table B.16
/// gives 1111 1111 1011 - 1 0000 0000 0000 = -5. The run puts it at n 4.
/// Then '11' with s 0 is Table B.14's run 0 level 1, +1 at n 5, and '10'
/// ends the block. QFS is 128, 0, 0, 0, -5, 1.
#[test]
fn the_escape_places_its_signed_level() -> Result<(), VideoError> {
    let mut bits = Vec::new();
    push(&mut bits, "100"); // B.12 row 1, size 0
    push(&mut bits, "0000 01"); // the Escape VLC of 7.2.2.3
    push(&mut bits, "000011"); // run 3
    push(&mut bits, "1111 1111 1011"); // Table B.16, signed_level -5
    push(&mut bits, "11 0"); // B.14 '11 s', run 0, level 1, s 0
    push(&mut bits, "10"); // B.14 End of Block
    let bytes = pack(&bits);
    let mut vlc = Vlc::new(&bytes);
    let mut predictors = DcPredictors::new(0)?;
    let qf = decode_block(&mut vlc, true, false, 0, &mut predictors, 0, false)?;
    assert_eq!(qf[0], 128, "QF[0][0]");
    assert_eq!(qf[2], 1, "QF[0][2] holds QFS[5] = 1, scan[0][0][2] is 5");
    assert_eq!(qf[9], -5, "QF[1][1] holds QFS[4] = -5, scan[0][1][1] is 4");
    assert_eq!(
        qf.iter().filter(|&&value| value != 0).count(),
        3,
        "the run coefficients and the tail stay zero"
    );

    // The positive bound of Table B.16: signed_level 0111 1111 1111 is
    // +2047, placed at n 1 by run 0.
    let mut predictors = DcPredictors::new(0)?;
    let qf = block(
        "100 0000 01 000000 0111 1111 1111 10",
        true,
        false,
        0,
        &mut predictors,
        0,
        false,
    )?;
    assert_eq!(qf[0], 128, "QF[0][0]");
    assert_eq!(qf[1], 2047, "QF[0][1] holds QFS[1] = 2047");

    // The other three ends of Table B.16, printed p. 137, each placed at n 1
    // the same way: '100' is Table B.12 size 0 so QFS[0] = 128, '0000 01'
    // is the Escape VLC, run 000000, then the 12-bit signed_level of
    // 7.2.2.3, then '10' ends the block. The table lists each value by row,
    // and the negative rows read as a 12-bit two's complement field:
    // - 1000 0000 0001 is the row -2047, and 2049 - 4096 = -2047.
    // - 1111 1111 1111 is the row -1, and 4095 - 4096 = -1.
    // - 0000 0000 0001 is the row +1, the smallest positive level.
    for (signed_level, expected) in [
        ("1000 0000 0001", -2047),
        ("1111 1111 1111", -1),
        ("0000 0000 0001", 1),
    ] {
        let mut predictors = DcPredictors::new(0)?;
        let qf = block(
            &format!("100 0000 01 000000 {signed_level} 10"),
            true,
            false,
            0,
            &mut predictors,
            0,
            false,
        )?;
        assert_eq!(qf[0], 128, "QF[0][0] for signed_level {signed_level}");
        assert_eq!(
            qf[1], expected,
            "QF[0][1] holds QFS[1] = {expected} for signed_level {signed_level}"
        );
        assert_eq!(
            qf.iter().filter(|&&value| value != 0).count(),
            2,
            "only QFS[0] and QFS[1] are coded for signed_level {signed_level}"
        );
    }
    Ok(())
}

/// 7.2.2.2, printed pp. 63 to 64: at the first coefficient of a non-intra
/// block, Table B.14's code '1 s' is used for run 0 level 1, and '11 s' at
/// every other coefficient, Notes 3 and 4.
///
/// Block: '1' with s 1 is the first coefficient, run 0 level -1 at n 0.
/// '11' with s 0 is run 0 level 1 at n 1. '10' ends the block. A decoder
/// that ignored the positional rule would read '11' with s 1 at n 0 and
/// lose the second coefficient, so QFS[1] = 1 is the assertion that
/// rejects it.
#[test]
fn the_first_coefficient_of_a_non_intra_block_uses_the_code_1s() -> Result<(), VideoError> {
    let mut predictors = DcPredictors::new(0)?;
    let qf = block("1 1 11 0 10", false, false, 0, &mut predictors, 0, false)?;
    assert_eq!(
        qf[0], -1,
        "QF[0][0] holds QFS[0] = -1, the position a non-intra block codes first"
    );
    assert_eq!(qf[1], 1, "QF[0][1] holds QFS[1] = 1 under the zigzag scan");
    assert_eq!(
        qf.iter().filter(|&&value| value != 0).count(),
        2,
        "every other coefficient stays zero"
    );
    Ok(())
}

/// 7.2.1, printed pp. 62 to 63, with Table 7-2: the predictors persist
/// across the blocks of a slice, the three colour components predict
/// independently, and a reset puts all three back to 128, 256, 512 and 1024
/// for intra_dc_precision 0 to 3.
///
/// Block 1, cc 0: '01' is Table B.12 row 2, size 2. The differential '01'
/// is 1, half_range is 2, so dct_diff = (1 + 1) - 4 = -2 and
/// QFS[0] = 128 - 2 = 126.
/// Block 2, cc 0: '101' is size 3. The differential '010' is 2, half_range
/// 4, so dct_diff = 3 - 8 = -5 and QFS[0] = 126 - 5 = 121.
/// Block 3, cc 1: '01' is Table B.13 row 2, size 1. The differential '1'
/// is 1, not below half_range 1, so dct_diff = 1 and QFS[0] = 128 + 1 =
/// 129. Block 4, cc 2: size 1 with differential '0', so dct_diff = -1 and
/// QFS[0] = 128 - 1 = 127 from cc 2's own predictor, which cc 0's and
/// cc 1's decodes did not touch. Table 7-2 resets all three predictors
/// alike, so a single shared predictor would read 129 - 1 = 128 here.
/// After a reset, block 5, cc 0: size 2, differential '10' is 2, not below
/// half_range 2, so dct_diff = 2 and QFS[0] = 128 + 2 = 130. A decoder
/// that failed to reset would read 121 + 2 = 123.
/// Then every precision in turn: a reset to precision p, and a size 0 DC
/// in each colour component, Table B.12's '100' for cc 0 and Table B.13's
/// '00' for cc 1 and cc 2, reads the reset value. Before the precision 1, 2
/// and 3 resets every component holds the previous precision's value, so a
/// reset that left any component alone, or put back the wrong value, fails.
#[test]
fn dc_predictors_follow_table_7_2_and_7_2_1() -> Result<(), VideoError> {
    let mut predictors = DcPredictors::new(0)?;
    let qf = block("01 01 10", true, false, 0, &mut predictors, 0, false)?;
    assert_eq!(qf[0], 126, "block 1, the reset predictor minus dct_diff 2");
    let qf = block("101 010 10", true, false, 0, &mut predictors, 0, false)?;
    assert_eq!(qf[0], 121, "block 2, the predictor persisted, 126 - 5");
    let qf = block("01 1 10", true, false, 1, &mut predictors, 0, false)?;
    assert_eq!(qf[0], 129, "block 3, the chrominance predictor of cc 1");
    let qf = block("01 0 10", true, false, 2, &mut predictors, 0, false)?;
    assert_eq!(
        qf[0], 127,
        "block 4, cc 2's own predictor untouched: a shared one would read 128"
    );
    predictors.reset(0)?;
    let qf = block("01 10 10", true, false, 0, &mut predictors, 0, false)?;
    assert_eq!(
        qf[0], 130,
        "block 5, the predictor reset to 128, not the stale 121"
    );
    for (precision, value) in [(0u32, 128i32), (1, 256), (2, 512), (3, 1024)] {
        predictors.reset(precision)?;
        for (cc, size_zero) in [(0usize, "100 10"), (1, "00 10"), (2, "00 10")] {
            let qf = block(
                size_zero,
                true,
                false,
                cc,
                &mut predictors,
                precision,
                false,
            )?;
            assert_eq!(
                qf[0], value,
                "cc {cc} after a reset to precision {precision}"
            );
        }
    }
    Ok(())
}

/// A stream cut inside a code refuses by name and never panics. After
/// thirteen decoded bits the read is inside the coefficient code '0100 s',
/// which needs a fourth bit the two final bytes do not hold.
#[test]
fn a_truncated_stream_is_refused_by_name() -> Result<(), VideoError> {
    let mut predictors = DcPredictors::new(0)?;
    let decoded = block(
        "101 011 11 1 011 0 010",
        true,
        false,
        0,
        &mut predictors,
        0,
        false,
    );
    assert_eq!(
        decoded,
        Err(VideoError::Truncated {
            structure: "MPEG-2 video"
        }),
        "a stream ending inside a code is a named truncation"
    );
    Ok(())
}

/// The macroblock tables decode their printed rows. Each bit string is a
/// row of the cited table, and each expected value is that row's columns.
#[test]
fn the_macroblock_tables_decode_their_printed_rows() -> Result<(), VideoError> {
    // Table B.1, printed p. 121: '00000011000' is increment 33 and
    // '00000001000' is the macroblock_escape.
    assert_eq!(
        with_reader("00000011000", decode_macroblock_address_increment)?,
        MacroblockAddress::Increment(33)
    );
    assert_eq!(
        with_reader("00000001000", decode_macroblock_address_increment)?,
        MacroblockAddress::Escape
    );

    // Table B.2, printed p. 122: '01' is quant 1, intra 1.
    assert_eq!(
        with_reader("01", |vlc| decode_macroblock_type(
            vlc,
            PictureCodingType::Intra
        ))?,
        MacroblockType {
            quant: true,
            motion_forward: false,
            motion_backward: false,
            pattern: false,
            intra: true,
        }
    );

    // Table B.3, printed p. 122: '00011' is Intra alone and '1' is
    // MC, Coded.
    assert_eq!(
        with_reader("00011", |vlc| decode_macroblock_type(
            vlc,
            PictureCodingType::Predictive
        ))?,
        MacroblockType {
            quant: false,
            motion_forward: false,
            motion_backward: false,
            pattern: false,
            intra: true,
        }
    );
    assert_eq!(
        with_reader("1", |vlc| decode_macroblock_type(
            vlc,
            PictureCodingType::Predictive
        ))?,
        MacroblockType {
            quant: false,
            motion_forward: true,
            motion_backward: false,
            pattern: true,
            intra: false,
        }
    );

    // Table B.4, printed p. 123: '10' is Interp, Not Coded, and '000010'
    // is Bwd, Coded, Quant.
    assert_eq!(
        with_reader("10", |vlc| decode_macroblock_type(
            vlc,
            PictureCodingType::Bidirectional
        ))?,
        MacroblockType {
            quant: false,
            motion_forward: true,
            motion_backward: true,
            pattern: false,
            intra: false,
        }
    );
    assert_eq!(
        with_reader("000010", |vlc| decode_macroblock_type(
            vlc,
            PictureCodingType::Bidirectional
        ))?,
        MacroblockType {
            quant: true,
            motion_forward: false,
            motion_backward: true,
            pattern: true,
            intra: false,
        }
    );

    // Table B.9, printed p. 127: '111' is cbp 60, '01011' is cbp 1,
    // '000000011' is cbp 27, and '000000001' is cbp 0, the row the table's
    // NOTE bars from the 4:2:0 chrominance structure.
    assert_eq!(with_reader("111", decode_coded_block_pattern)?, 60);
    assert_eq!(with_reader("01011", decode_coded_block_pattern)?, 1);
    assert_eq!(with_reader("000000011", decode_coded_block_pattern)?, 27);
    assert_eq!(with_reader("000000001", decode_coded_block_pattern)?, 0);

    // Table B.10, printed p. 128: '1' is motion_code 0, '010' is 1,
    // '011' is -1, '00011' is -3, '00000011001' is -16 and
    // '00000011000' is 16.
    assert_eq!(with_reader("1", decode_motion_code)?, 0);
    assert_eq!(with_reader("010", decode_motion_code)?, 1);
    assert_eq!(with_reader("011", decode_motion_code)?, -1);
    assert_eq!(with_reader("00011", decode_motion_code)?, -3);
    assert_eq!(with_reader("00000011001", decode_motion_code)?, -16);
    assert_eq!(with_reader("00000011000", decode_motion_code)?, 16);

    // Table B.11, printed p. 129: '11' is -1, '0' is 0 and '10' is 1.
    assert_eq!(with_reader("11", decode_dmvector)?, -1);
    assert_eq!(with_reader("0", decode_dmvector)?, 0);
    assert_eq!(with_reader("10", decode_dmvector)?, 1);
    Ok(())
}

/// Decodes one element from its own bit string, which is a row cited in
/// the calling test.
fn with_reader<T>(
    pattern: &str,
    decode: impl FnOnce(&mut Vlc) -> Result<T, VideoError>,
) -> Result<T, VideoError> {
    let bytes = packed(pattern);
    let mut vlc = Vlc::new(&bytes);
    decode(&mut vlc)
}

/// Table B.14's short rows, each placed by its run, and Table 7-3's rule
/// that `intra_vlc_format` selects B.15 for intra blocks only. A non-intra
/// block, worked by hand from the extract's B.14 rows, then Figure 7-2:
///   '1 0'        Note 3, first coefficient, run 0 level +1, QFS[0] = 1.
///   '011 0'      run 1 level 1: QFS[1] stays 0, QFS[2] = 1.
///   '0100 1'     run 0 level 2, s 1: QFS[3] = -2.
///   '0101 0'     run 2 level 1: QFS[4] and [5] 0, QFS[6] = 1.
///   '0010 1 0'   run 0 level 3: QFS[7] = 3.
///   '0011 1 0'   run 3 level 1: QFS[8] to [10] 0, QFS[11] = 1.
///   '0011 0 1'   run 4 level 1, s 1: QFS[12] to [15] 0, QFS[16] = -1.
///   '0001 10 0'  run 1 level 2: QFS[17] 0, QFS[18] = 2.
///   '0000 110 0' run 0 level 4: QFS[19] = 4.
///   '10'         End of Block.
/// Figure 7-2 puts QFS index n at the (v, u) whose entry is n, so the raster
/// positions v * 8 + u are 0, 8, 16, 3, 10, 25, 12, 26 and 33.
#[test]
fn table_b14_short_rows_place_by_run_and_non_intra_ignores_intra_vlc_format()
-> Result<(), VideoError> {
    let pattern =
        "1 0  011 0  0100 1  0101 0  0010 1 0  0011 1 0  0011 0 1  0001 10 0  0000 110 0  10";
    let mut expected = [0i32; 64];
    for (raster, value) in [
        (0, 1),
        (8, 1),
        (16, -2),
        (3, 1),
        (10, 3),
        (25, 1),
        (12, -1),
        (26, 2),
        (33, 4),
    ] {
        if let Some(slot) = expected.get_mut(raster) {
            *slot = value;
        }
    }
    for intra_vlc_format in [false, true] {
        let mut predictors = DcPredictors::new(0)?;
        let qf = block(
            pattern,
            false,
            intra_vlc_format,
            0,
            &mut predictors,
            0,
            false,
        )?;
        assert_eq!(
            qf, expected,
            "a non-intra block reads Table B.14 whatever intra_vlc_format says, \
             intra_vlc_format {intra_vlc_format}"
        );
    }
    Ok(())
}

/// The repository's transcription of H.262 (02/2000), read at compile time so
/// that every row below comes from it and none from vlc.rs.
const LLD: &str = include_str!("../../../docs/lld/codecs.md");

/// The stretch of the transcription from the heading `start` to the next
/// `until`. The heading must occur exactly once and `until` must follow it,
/// so a renamed or missing section fails the test by name rather than
/// falling back to the whole document or to nothing.
fn section(start: &str, until: &str) -> &'static str {
    assert_eq!(
        LLD.matches(start).count(),
        1,
        "the transcription holds the heading '{start}' exactly once"
    );
    let found = LLD
        .find(start)
        .and_then(|from| LLD.get(from..))
        .and_then(|rest| rest.find(until).and_then(|end| rest.get(..end)));
    assert!(
        found.is_some(),
        "the transcription's section '{start}' ends at '{until}'"
    );
    found.unwrap_or_default()
}

/// The data rows of the one Markdown table in `text`, each a list of
/// trimmed cells. The header row and its rule are checked and dropped, and
/// every row must carry exactly `width` cells, so a row the parse cannot
/// read fails the test rather than being skipped.
fn table(text: &str, width: usize) -> Vec<Vec<&str>> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('|'))
        .collect();
    let rule = lines.get(1).map(|line| cells(line)).unwrap_or_default();
    assert!(
        rule.len() == width
            && rule
                .iter()
                .all(|cell| !cell.is_empty() && cell.chars().all(|c| c == '-')),
        "a header and its rule of {width} cells open the table, got {rule:?}"
    );
    lines
        .iter()
        .skip(2)
        .map(|line| {
            let row = cells(line);
            assert_eq!(row.len(), width, "a table row of {width} cells: {line}");
            row
        })
        .collect()
}

/// The trimmed cells of one Markdown table line.
fn cells(line: &str) -> Vec<&str> {
    line.trim_start_matches('|')
        .trim_end_matches('|')
        .split('|')
        .map(str::trim)
        .collect()
}

/// The (code, value) pairs of a table printed as two code and value pairs
/// per line, Tables B.1 and B.9, in reading order.
fn pairs<'a>(rows: &[Vec<&'a str>]) -> Vec<(&'a str, &'a str)> {
    let mut pairs = Vec::new();
    for row in rows {
        if let [left_code, left_value, right_code, right_value] = row.as_slice() {
            pairs.push((*left_code, *left_value));
            pairs.push((*right_code, *right_value));
        }
    }
    pairs
}

/// A transcription cell parsed as a number, failing the test by name when
/// it is not one.
fn number<T: std::str::FromStr + Default>(cell: &str, what: &str) -> T {
    let parsed = cell.parse::<T>();
    assert!(parsed.is_ok(), "{what}: '{cell}' is a number");
    parsed.unwrap_or_default()
}

/// A 0 or 1 flag cell of Tables B.2 to B.4.
fn flag(cell: &str) -> bool {
    assert!(
        cell == "0" || cell == "1",
        "a flag cell is 0 or 1, got '{cell}'"
    );
    cell == "1"
}

/// The (code, run, level) rows of Table B.14 or B.15 as the transcription
/// prints them, and the rows held outside them: End of Block, Escape and
/// B.14's positional '1 s' and '11 s' of Notes 3 and 4, each as its code
/// cell and its run cell.
type CoefficientRows = (Vec<(String, usize, i32)>, Vec<(String, String)>);

fn coefficient_rows(start: &str, until: &str) -> CoefficientRows {
    let mut rows = Vec::new();
    let mut held = Vec::new();
    for row in table(section(start, until), 3) {
        let [code, run, level] = row.as_slice() else {
            continue;
        };
        let numeric = (run.parse::<usize>(), level.parse::<i32>());
        match numeric {
            (Ok(run), Ok(level)) if !code.contains('(') => {
                let unsigned = code.strip_suffix('s');
                assert!(
                    unsigned.is_some(),
                    "coefficient row {code} lacks its sign marker s"
                );
                let code = unsigned.unwrap_or_default().trim().to_owned();
                rows.push((code, run, level));
            }
            _ => held.push(((*code).to_owned(), (*run).to_owned())),
        }
    }
    (rows, held)
}

/// One of Figures 7-2 and 7-3 as the transcription prints it, inverted: the
/// raster position v * 8 + u of each QFS index n. The figure must hold eight
/// rows v=0 to v=7 of eight entries, and the entries must be a permutation of
/// 0 to 63, or the test fails by name.
fn scan_raster(title: &str, until: &str) -> [usize; 64] {
    let text = section(title, until);
    let mut lines = text.lines().skip(1);
    let header = lines.next().unwrap_or_default();
    assert!(
        header.trim().starts_with("u=0"),
        "{title}: the column header follows the title, got '{header}'"
    );
    let mut raster = [usize::MAX; 64];
    let mut entries = 0usize;
    let mut rows = 0usize;
    for (v, line) in lines.filter(|line| !line.trim().is_empty()).enumerate() {
        let rest = line.trim().strip_prefix(&format!("v={v}"));
        assert!(rest.is_some(), "{title}: row v={v} in order, got '{line}'");
        let row: Vec<&str> = rest.unwrap_or_default().split_whitespace().collect();
        assert_eq!(row.len(), 8, "{title}: row v={v} holds eight entries");
        for (u, entry) in row.iter().enumerate() {
            let n: usize = number(entry, title);
            let slot = raster.get_mut(n);
            assert!(
                slot.as_ref().is_some_and(|slot| **slot == usize::MAX),
                "{title}: entry {n} at v={v} u={u} is below 64 and appears once"
            );
            if let Some(slot) = slot {
                *slot = v * 8 + u;
            }
            entries += 1;
        }
        rows += 1;
    }
    assert_eq!(rows, 8, "{title}: eight rows");
    assert_eq!(entries, 64, "{title}: sixty-four entries");
    let mut positions = raster.to_vec();
    positions.sort_unstable();
    assert_eq!(
        positions,
        (0..64).collect::<Vec<usize>>(),
        "{title} is a permutation of 0 to 63"
    );
    raster
}

/// Figure 7-2, the zigzag, inverted from the transcription.
fn zigzag_raster() -> [usize; 64] {
    scan_raster("Figure 7-2, scan[0][v][u], alternate_scan 0", "\n\n")
}

/// Figure 7-3, the alternate scan, inverted from the transcription.
fn alternate_raster() -> [usize; 64] {
    scan_raster("Figure 7-3, scan[1][v][u], alternate_scan 1", "```")
}

/// Review of slice 2, S3. Every numbered row of Tables B.14 and B.15, from
/// the transcription, decodes to its own run and level. Each row is placed in
/// a block of its own: for B.14 a non-intra block opened by '1 0', Note 3's
/// first coefficient, so the row lands at QFS[1 + run], and for B.15 an intra
/// block opened by Table B.12's '100', a DC of size 0, so it lands at the same
/// place. Each block closes with its table's End of Block. The transcription
/// prints 114 B.14 rows, of which End of Block, Escape and the '1 s' and
/// '11 s' of Notes 3 and 4 are held out, and 113 B.15 rows, of which End of
/// Block and Escape are held out.
#[test]
fn every_row_of_tables_b14_and_b15_decodes_to_its_run_and_level() -> Result<(), VideoError> {
    let raster = zigzag_raster();
    let (b14, b14_held) = coefficient_rows(
        "Table B.14, DCT coefficients Table zero, printed pp. 130 to 133.",
        "Table B.15,",
    );
    let (b15, b15_held) = coefficient_rows(
        "Table B.15, DCT coefficients Table one, printed pp. 134 to 137.",
        "### Clause 7.3",
    );
    assert_eq!(b14.len(), 110, "the transcription's numbered B.14 rows");
    assert_eq!(b15.len(), 111, "the transcription's numbered B.15 rows");
    let held = |rows: &[(&str, &str)]| -> Vec<(String, String)> {
        rows.iter()
            .map(|&(code, run)| (code.to_owned(), run.to_owned()))
            .collect()
    };
    assert_eq!(
        b14_held,
        held(&[
            ("10 (Note 2)", "End of Block"),
            ("1 s (Note 3)", "0"),
            ("11 s (Note 4)", "0"),
            ("0000 01", "Escape"),
        ]),
        "the B.14 rows held outside the numbered rows"
    );
    assert_eq!(
        b15_held,
        held(&[("0110 (Note 2)", "End of Block"), ("0000 01", "Escape")]),
        "the B.15 rows held outside the numbered rows"
    );
    for (intra_vlc_format, rows) in [(false, &b14), (true, &b15)] {
        for (code, run, level) in rows {
            let pattern = if intra_vlc_format {
                format!("100 {code} 0 0110")
            } else {
                format!("1 0 {code} 0 10")
            };
            let mut predictors = DcPredictors::new(0)?;
            let qf = block(
                &pattern,
                intra_vlc_format,
                intra_vlc_format,
                0,
                &mut predictors,
                0,
                false,
            )?;
            let at = raster.get(1 + run).copied().unwrap_or(usize::MAX);
            assert_eq!(
                qf.get(at).copied(),
                Some(*level),
                "row '{code}' run {run} level {level}, intra_vlc_format {intra_vlc_format}"
            );
        }
    }
    Ok(())
}

/// Review of slice 2 pass 2, S-B. Every row of Table B.1, printed p. 121,
/// from the transcription, decodes to its printed increment, and the
/// macroblock_escape row to the escape. The table prints 34 entries.
#[test]
fn every_row_of_table_b1_decodes_to_its_increment() -> Result<(), VideoError> {
    let rows = table(
        section(
            "Table B.1, macroblock_address_increment, printed p. 121.",
            "Tables B.2 to B.8",
        ),
        4,
    );
    let rows = pairs(&rows);
    assert_eq!(rows.len(), 34, "the transcription's Table B.1 entries");
    for (code, value) in rows {
        let expected = if value == "macroblock_escape" {
            MacroblockAddress::Escape
        } else {
            MacroblockAddress::Increment(number(value, "a Table B.1 increment"))
        };
        assert_eq!(
            with_reader(code, decode_macroblock_address_increment)?,
            expected,
            "Table B.1 row '{code}'"
        );
    }
    Ok(())
}

/// Review of slice 2 pass 2, S-B. Every row of Tables B.2, B.3 and B.4,
/// printed pp. 122 to 123, from the transcription, decodes to its printed
/// macroblock_quant, motion_forward, motion_backward, pattern and intra
/// columns. Every row of the three prints spatial_temporal_weight_code_flag
/// 0 and the class 0, which the decoder does not return, so the test checks
/// the transcription says so. The tables print 2, 7 and 11 rows.
#[test]
fn every_row_of_tables_b2_to_b4_decodes_to_its_flags() -> Result<(), VideoError> {
    for (start, until, picture_coding_type, count) in [
        (
            "Table B.2, I-pictures, printed p. 122.",
            "Table B.3,",
            PictureCodingType::Intra,
            2,
        ),
        (
            "Table B.3, P-pictures, printed p. 122.",
            "Table B.4,",
            PictureCodingType::Predictive,
            7,
        ),
        (
            "Table B.4, B-pictures, printed p. 123.",
            "Table B.5,",
            PictureCodingType::Bidirectional,
            11,
        ),
    ] {
        let rows = table(section(start, until), 9);
        assert_eq!(rows.len(), count, "the transcription's rows of {start}");
        for row in &rows {
            let [
                code,
                quant,
                forward,
                backward,
                pattern,
                intra,
                weight,
                _,
                class,
            ] = row.as_slice()
            else {
                continue;
            };
            assert!(
                *weight == "0" && *class == "0",
                "{start} row '{code}' carries flag 0 and class 0"
            );
            let expected = MacroblockType {
                quant: flag(quant),
                motion_forward: flag(forward),
                motion_backward: flag(backward),
                pattern: flag(pattern),
                intra: flag(intra),
            };
            assert_eq!(
                with_reader(code, |vlc| decode_macroblock_type(vlc, picture_coding_type))?,
                expected,
                "{start} row '{code}'"
            );
        }
    }
    Ok(())
}

/// Review of slice 2 pass 2, S-B. Every row of Table B.9, printed p. 127,
/// from the transcription, decodes to its printed cbp. The table prints 64
/// entries, the last marked by its NOTE.
#[test]
fn every_row_of_table_b9_decodes_to_its_cbp() -> Result<(), VideoError> {
    let rows = table(
        section(
            "Table B.9, coded_block_pattern, printed p. 127.",
            "The NOTE says the cbp 0 entry",
        ),
        4,
    );
    let rows = pairs(&rows);
    assert_eq!(rows.len(), 64, "the transcription's Table B.9 entries");
    for (code, value) in rows {
        let cbp: u32 = number(value.trim_end_matches("(Note)").trim(), "a Table B.9 cbp");
        assert_eq!(
            with_reader(code, decode_coded_block_pattern)?,
            cbp,
            "Table B.9 row '{code}'"
        );
    }
    Ok(())
}

/// Review of slice 2 pass 2, S-B. Every row of Table B.10, printed p. 128,
/// and of Table B.11, printed p. 129, from the transcription, decodes to its
/// printed value. The tables print 33 and 3 rows.
#[test]
fn every_row_of_tables_b10_and_b11_decodes_to_its_value() -> Result<(), VideoError> {
    let motion = table(
        section("Table B.10, motion_code, printed p. 128.", "Table B.11,"),
        2,
    );
    assert_eq!(motion.len(), 33, "the transcription's Table B.10 rows");
    for row in &motion {
        let [code, value] = row.as_slice() else {
            continue;
        };
        let expected: i32 = number(value, "a Table B.10 motion_code");
        assert_eq!(
            with_reader(code, decode_motion_code)?,
            expected,
            "Table B.10 row '{code}'"
        );
    }
    let dmvector = table(
        section("Table B.11, dmvector[t], printed p. 129.", "Table B.12,"),
        2,
    );
    assert_eq!(dmvector.len(), 3, "the transcription's Table B.11 rows");
    for row in &dmvector {
        let [code, value] = row.as_slice() else {
            continue;
        };
        let expected: i32 = number(value, "a Table B.11 dmvector");
        assert_eq!(
            with_reader(code, decode_dmvector)?,
            expected,
            "Table B.11 row '{code}'"
        );
    }
    Ok(())
}

/// Review of slice 2 pass 2, S-B. Every row of Tables B.12 and B.13, printed
/// p. 129, from the transcription, decodes to its printed dct_dc_size. Each
/// row opens an intra block at intra_dc_precision 3, whose predictors Table
/// 7-2 resets to 1024, with a differential of '0' then size - 1 ones. By
/// 7.2.1 that differential is 2^(size - 1) - 1, below half_range
/// 2^(size - 1), so dct_diff = 2^(size - 1) - 2^size = -2^(size - 1) and
/// QFS[0] = 1024 - 2^(size - 1). Size 0 has no differential and QFS[0] is
/// 1024. Every size of 0 to 11 so gives its own DC, from 1024 at size 0
/// down to 1023, 1022, 1020 and on to 0 at size 11, all within the 0 to
/// 2047 of precision 3. Table B.14's End of Block '10' closes the block, so
/// a size read wrong also misreads the code after it. The tables print 12
/// rows each. B.12 is read for cc 0 and B.13 for cc 1 and cc 2, Table 7-1.
#[test]
fn every_row_of_tables_b12_and_b13_decodes_to_its_size() -> Result<(), VideoError> {
    let luminance = table(
        section(
            "Table B.12, dct_dc_size_luminance, printed p. 129.",
            "Table B.13,",
        ),
        2,
    );
    let chrominance = table(
        section(
            "Table B.13, dct_dc_size_chrominance, printed p. 129.",
            "Table B.14,",
        ),
        2,
    );
    assert_eq!(luminance.len(), 12, "the transcription's Table B.12 rows");
    assert_eq!(chrominance.len(), 12, "the transcription's Table B.13 rows");
    for (rows, components) in [(&luminance, &[0usize][..]), (&chrominance, &[1, 2][..])] {
        for row in rows {
            let [code, value] = row.as_slice() else {
                continue;
            };
            let size: u32 = number(value, "a dct_dc_size");
            let (differential, dc) = match size {
                0 => (String::new(), 1024),
                _ => (
                    format!("0{}", "1".repeat(usize::try_from(size - 1).unwrap_or(0))),
                    1024 - (1i32 << (size - 1)),
                ),
            };
            for &cc in components {
                let mut predictors = DcPredictors::new(3)?;
                let qf = block(
                    &format!("{code} {differential} 10"),
                    true,
                    false,
                    cc,
                    &mut predictors,
                    3,
                    false,
                )?;
                let mut expected = [0i32; 64];
                expected[0] = dc;
                assert_eq!(qf, expected, "row '{code}', size {size}, cc {cc}");
            }
        }
    }
    Ok(())
}

/// Review of slice 2 pass 2, S-B. Every entry of Figures 7-2 and 7-3,
/// printed p. 65, from the transcription, places its coefficient. Each QFS
/// index n is reached by one escape, 7.2.2.3: the Escape VLC '0000 01', the
/// run n in six bits and signed_level '0000 0000 0001', +1 by Table B.16,
/// in a non-intra block whose first position is n 0, so 7.2.2.4 puts +1 at
/// QFS[n]. By 7.3 QF[v][u] = QFS[scan[alternate_scan][v][u]], so the +1
/// lands at the raster position v * 8 + u whose figure entry is n, and
/// every other coefficient is zero.
#[test]
fn every_entry_of_figures_7_2_and_7_3_places_its_coefficient() -> Result<(), VideoError> {
    for (alternate_scan, raster) in [(false, zigzag_raster()), (true, alternate_raster())] {
        for (n, &at) in raster.iter().enumerate() {
            let mut predictors = DcPredictors::new(0)?;
            let qf = block(
                &format!("0000 01 {n:06b} 0000 0000 0001 10"),
                false,
                false,
                0,
                &mut predictors,
                0,
                alternate_scan,
            )?;
            let mut expected = [0i32; 64];
            if let Some(slot) = expected.get_mut(at) {
                *slot = 1;
            }
            assert_eq!(
                qf, expected,
                "QFS[{n}] lands at raster {at}, alternate_scan {alternate_scan}"
            );
        }
    }
    Ok(())
}

/// Review of slice 2, D1, 6.2.6 and 7.2.2.4. A block whose last coefficient is
/// at position 63 still ends with its End of Block, so the next block reads
/// from the bit after it. Block 1, non-intra: '1 0' puts +1 at QFS[0], the
/// escape '0000 01' with run 62, '111110', and level +1, '0000 0000 0001',
/// puts +1 at QFS[63], and '10' closes it. Block 2: '1 1' is -1 at QFS[0],
/// '11 0' is +1 at QFS[1], '10' closes it.
#[test]
fn a_block_filled_to_coefficient_63_still_reads_its_end_of_block() -> Result<(), VideoError> {
    let raster = zigzag_raster();
    let bytes = packed("1 0 0000 01 111110 0000 0000 0001 10  1 1 11 0 10");
    let mut vlc = Vlc::new(&bytes);
    let mut predictors = DcPredictors::new(0)?;
    let first = decode_block(&mut vlc, false, false, 0, &mut predictors, 0, false)?;
    assert_eq!(
        first.get(raster[63]).copied(),
        Some(1),
        "QFS[63] of block 1"
    );
    let second = decode_block(&mut vlc, false, false, 0, &mut predictors, 0, false)?;
    assert_eq!(
        second.get(raster[0]).copied(),
        Some(-1),
        "QFS[0] of block 2"
    );
    assert_eq!(second.get(raster[1]).copied(), Some(1), "QFS[1] of block 2");
    Ok(())
}

/// The refusal 7.2.1's range gives a reconstructed DC.
const DC_RANGE: &str = "a reconstructed DC outside the range 7.2.1 requires";

/// Review of slice 2 pass 2, S-B. Table 7-2 and the 7.2.1 range, exactly at
/// each limit. The bitstream requires QFS[0] in 0 to 2^(8 + p) - 1 for
/// intra_dc_precision p, so the limits are 255, 511, 1023 and 2047. At each
/// precision two cc 0 intra blocks follow one another in one stream, so the
/// second predicts from the first.
///
/// Block 1 codes a Table B.12 size whose all ones differential, 2^size - 1,
/// is not below half_range 2^(size - 1), so dct_diff = 2^size - 1:
///   p 0: '1111 10' size 7, '111 1111' 127, 128 + 127 = 255.
///   p 1: '1111 110' size 8, '1111 1111' 255, 256 + 255 = 511.
///   p 2: '1111 1110' size 9, '1 1111 1111' 511, 512 + 511 = 1023.
///   p 3: '1111 1111 0' size 10, '11 1111 1111' 1023, 1024 + 1023 = 2047.
/// Each is exactly the limit, accepted, and '10' closes the block.
/// Block 2 codes '00', Table B.12 size 1, and differential '1', which is not
/// below half_range 1, so dct_diff = 1 and QFS[0] is the limit plus 1,
/// refused with 7.2.1's reason.
///
/// The lower bound at precision 0: block 1 is '1111 110' size 8 with
/// differential '0111 1111' 127, below half_range 128, so dct_diff =
/// (127 + 1) - 256 = -128 and QFS[0] = 128 - 128 = 0, accepted. Block 2 is
/// '00' size 1 with differential '0', below half_range 1, so dct_diff =
/// (0 + 1) - 2 = -1 and QFS[0] = -1, refused.
///
/// A size 0 DC reads the reset predictor, 128, 256, 512 or 1024.
#[test]
fn the_7_2_1_range_holds_exactly_at_every_precision_of_table_7_2() -> Result<(), VideoError> {
    for (precision, reset) in [(0u32, 128i32), (1, 256), (2, 512), (3, 1024)] {
        let mut predictors = DcPredictors::new(precision)?;
        let qf = block("100 10", true, false, 0, &mut predictors, precision, false)?;
        assert_eq!(qf[0], reset, "the reset predictor at precision {precision}");
    }
    for (precision, first, limit) in [
        (0u32, "1111 10  111 1111", 255i32),
        (1, "1111 110  1111 1111", 511),
        (2, "1111 1110  1 1111 1111", 1023),
        (3, "1111 1111 0  11 1111 1111", 2047),
        (0, "1111 110  0111 1111", 0),
    ] {
        let (second, past) = if limit == 0 {
            ("00 0", -1)
        } else {
            ("00 1", limit + 1)
        };
        let bytes = packed(&format!("{first} 10  {second} 10"));
        let mut vlc = Vlc::new(&bytes);
        let mut predictors = DcPredictors::new(precision)?;
        let accepted = decode_block(&mut vlc, true, false, 0, &mut predictors, precision, false)?;
        assert_eq!(
            accepted[0], limit,
            "a DC of exactly {limit} at precision {precision} is accepted"
        );
        let refused = decode_block(&mut vlc, true, false, 0, &mut predictors, precision, false);
        assert!(
            matches!(
                refused,
                Err(VideoError::Malformed { reason, .. }) if reason == DC_RANGE
            ),
            "a DC of {past} at precision {precision} is refused by 7.2.1's range, got {refused:?}"
        );
    }
    Ok(())
}
