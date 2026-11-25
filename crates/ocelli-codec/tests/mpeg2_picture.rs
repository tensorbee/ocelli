//! Fixture tests for the picture layer of the MPEG-2 video decoder,
//! Rec. ITU-T H.262 (02/2000) 6.2.3 to 6.2.6 and 7.6, slices 4a and 4b1 of
//! F-242: INTRA FRAME pictures, and P FRAME pictures with frame-based
//! forward prediction. Every bitstream below is hand assembled with
//! each byte commented by its syntax elements, and every expected sample is
//! hand computed from the clauses with the working shown, never from the
//! implementation.
//!
//! The first streams carry one 16 by 16 macroblock, or two macroblock rows
//! where a test needs two slices, with the picture coding extension the
//! specification requires and no quant matrix extension, so the default
//! matrices of 6.3.11 apply. The later streams are written as bit strings
//! of their syntax elements and packed by `packed`, each element named in
//! the comment beside it, and pin the paths the first ones leave open:
//! several macroblocks per row, distinct chrominance, saturation, the
//! macroblock quantiser, the coding extension's switches, a downloaded
//! matrix and the matrices it leaves for the next picture, slices that
//! start mid row, user data and zero stuffing.
//!
//! Three rules of the syntax shape every stream. 6.2.6: every intra block
//! closes with End of Block, Table B.14's '10' under intra_vlc_format 0,
//! even a block that codes no AC coefficient. 6.2.4: a slice's macroblocks
//! end where nextbits() is 23 zero bits, so a slice is followed by zero
//! stuffing to the byte boundary and then the next start code, or by the
//! end of the picture's bytes. 6.3.10: frame_pred_frame_dct shall be 1 in
//! a progressive sequence, so the dct_type test uses an interlaced one.
//!
//! Slice 5 adds the field pictures at the end of the file, each decoded
//! through `decode_field_picture` and checked field line by field line on
//! the frame the two fields build.

use ocelli_codec::video::VideoError;
use ocelli_codec::video::mpeg2::motion::{ChromaFormat, FieldParity, PictureStructure};
use ocelli_codec::video::mpeg2::picture::{
    FieldOutcome, FirstField, Frame, Level, QuantMatrices, SequenceParams, decode_field_picture,
    decode_picture, picture_structure,
};
use ocelli_codec::video::mpeg2::vlc::PictureCodingType;

/// The sequence parameters of the tests: 4:2:0, no scalability. Each test
/// passes `QuantMatrices::defaults()`, the default matrices of 6.3.11,
/// unless it says otherwise.
fn sequence(horizontal_size: u32, vertical_size: u32, progressive: bool) -> SequenceParams {
    SequenceParams {
        horizontal_size,
        vertical_size,
        chroma_format: ChromaFormat::Chroma420,
        progressive,
        scalable: false,
        // The High level, whose Table 8-8 f_code bounds are the loosest
        // this slice admits, so a refusal here is the picture layer's and
        // not the level's.
        level: Level::High,
    }
}

/// Every sample of `plane` equals `value`.
fn plane_is(plane: &[u8], value: u8) -> bool {
    plane.iter().all(|&sample| sample == value)
}

/// The picture header the tests share: an I picture with the picture
/// coding extension the specification requires.
///
/// `frame_pred_frame_dct` 1 leaves no dct_type in the macroblock and
/// describes a progressive frame. 0 adds dct_type and describes an
/// interlaced frame, progressive_frame 0, because 6.3.10 requires
/// frame_pred_frame_dct 1 in a progressive sequence and chroma_420_type
/// equal to progressive_frame under 4:2:0.
fn header(frame_pred_frame_dct: bool, q_scale_type: bool) -> [u8; 17] {
    // The extension's flag byte: top_field_first 1, frame_pred_frame_dct,
    // concealment_motion_vectors 0, q_scale_type, intra_vlc_format 0,
    // alternate_scan 0, repeat_first_field 0, chroma_420_type equal to
    // progressive_frame, which is frame_pred_frame_dct here.
    let flags = 0b1000_0000
        | u8::from(frame_pred_frame_dct) << 6
        | u8::from(q_scale_type) << 4
        | u8::from(frame_pred_frame_dct);
    // progressive_frame, composite_display_flag 0, byte alignment 000000.
    let last = u8::from(frame_pred_frame_dct) << 7;
    [
        0x00, 0x00, 0x01, 0x00, // picture_start_code, 6.2.3
        0x00, // temporal_reference bits 0 to 7, 00000000
        0x08, // temporal_reference bits 8 and 9 (00), picture_coding_type 001 (I), vbv_delay bits 0 to 2 (000)
        0x00, // vbv_delay bits 3 to 10
        0x00, // vbv_delay bits 11 to 15 (00000), extra_bit_picture 0, byte alignment 00
        0x00, 0x00, 0x01, 0xB5,  // extension_start_code, 6.2.3.1
        0x8F,  // extension_start_code_identifier 1000, f_code[0][0] 1111
        0xFF,  // f_code[0][1] 1111, f_code[1][0] 1111
        0xF3,  // f_code[1][1] 1111, intra_dc_precision 00 (8 bits), picture_structure 11 (frame)
        flags, // the extension's flag byte, described above
        last,  // progressive_frame, composite_display_flag 0, byte alignment
    ]
}

/// sequence_end_code, 6.2.1 Table 6-1, which closes the last slice of a
/// stream.
const SEQUENCE_END: [u8; 4] = [0x00, 0x00, 0x01, 0xB7];

/// An I picture of one macroblock whose six blocks carry the DC alone.
///
/// Bits after the slice start code: quantiser_scale_code 00001,
/// extra_bit_slice 0, macroblock_address_increment '1' (Table B.1,
/// increment 1), macroblock_type '1' (Table B.2, intra). Each luminance
/// block is dct_dc_size_luminance '100' (Table B.12, size 0) then End of
/// Block '10', each chrominance block dct_dc_size_chrominance '00'
/// (Table B.13, size 0) then '10'. That is 8 + 4 * 5 + 2 * 4 = 36 bits,
/// padded with four zero bits to five bytes:
/// 00001011 10010100 10100101 00100010 0010 0000.
///
/// Working, per clause. 7.2.1: intra_dc_precision 0 gives the DC
/// predictors of Table 7-2 their reset value 128, and a dct_dc_size of 0
/// gives dct_diff 0, so every DC is QFS[0] = 128. 7.4.1: F[0][0] =
/// intra_dc_mult * QF[0][0] = 8 * 128 = 1024. 7.5 and Annex A: the IDCT
/// of a DC alone block is 1/4 * C(0) * C(0) * F[0][0] = 1024 / 8 = 128 at
/// every sample. 7.6.8: an intra block has no prediction, so the decoded
/// sample is that 128 saturated to 0 through 255, still 128.
#[test]
fn intra_dc_only_picture_is_uniform_128() -> Result<(), VideoError> {
    let picture: Vec<u8> = [
        header(true, false).as_slice(),
        // slice_start_code, slice_vertical_position 1, 6.2.4
        &[0x00, 0x00, 0x01, 0x01],
        // quantiser_scale_code 00001, extra_bit_slice 0,
        // macroblock_address_increment 1, macroblock_type 1 (intra)
        &[0x0B],
        // block 0 '100' '10', block 1 '100'
        &[0x94],
        // block 1 '10', block 2 '100' '10', block 3 first bit '1'
        &[0xA5],
        // block 3 '00' '10', block 4 '00' '10'
        &[0x22],
        // block 5 '00' '10', four zero bits of stuffing
        &[0x20],
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    assert_eq!(frame.width, 16, "one macroblock of luminance width");
    assert_eq!(frame.height, 16, "one macroblock of luminance height");
    assert_eq!(frame.y.len(), 256, "the luminance plane holds 256 samples");
    assert_eq!(frame.chroma_width(), 8, "4:2:0 halves the width");
    assert_eq!(frame.chroma_height(), 8, "4:2:0 halves the height");
    assert!(
        plane_is(&frame.y, 128),
        "the luminance plane is uniform 128, from 8 * 128 / 8, clauses 7.4.1, 7.5 and 7.6.8"
    );
    assert!(
        plane_is(&frame.cb, 128),
        "the blue chrominance plane is uniform 128"
    );
    assert!(
        plane_is(&frame.cr, 128),
        "the red chrominance plane is uniform 128"
    );
    Ok(())
}

/// The same picture with one AC coefficient in block 0, to pin the IDCT
/// path. This stream ends at the end of its bytes with no start code
/// after it, the boundary decode_picture documents.
///
/// Bits after the slice start code: quantiser_scale_code 00101,
/// extra_bit_slice 0, increment '1', macroblock_type '1'. Block 0 is
/// '100' (size 0), then Table B.14's '11' with sign bit s 0, run 0 and
/// level +1, then End of Block '10'. Blocks 1 to 3 are '100' '10' and
/// blocks 4 and 5 '00' '10'. That is 8 + 8 + 15 + 8 = 39 bits, padded
/// with one zero bit: 00101011 10011010 10010100 10100100 01000100.
///
/// Working, per clause. q_scale_type 1 and quantiser_scale_code 5 give
/// quantiser_scale 5 from Table 7-6's non linear column. Block 0: the DC
/// is 128 as above, so F[0][0] = 1024. The AC coefficient is the second
/// of the zigzag scan of 7.3, alternate_scan 0, which is QF[v][u] with
/// v 0 and u 1. 7.4.2.3: F[0][1] = (2 * QF + k) * W[0][1] *
/// quantiser_scale / 32 with k 0 for intra and the default intra weight
/// W[0][1] = 16, so F[0][1] = 2 * 16 * 5 / 32 = 5. 7.4.4: the sum of the
/// block is 1024 + 5 = 1029, odd, so no mismatch correction applies.
/// 7.5 and Annex A: f(y, x) = 128 + 1/4 * C(0) * C(1) * 5 * cos((2x + 1) *
/// pi / 16) = 128 + 0.88388 * cos((2x + 1) * pi / 16) for every row y,
/// with cos of pi/16, 3pi/16, 5pi/16 and 7pi/16 equal to 0.98079,
/// 0.83147, 0.55557 and 0.19509. Columns 0 to 7 are 128.867, 128.735,
/// 128.491, 128.172, 127.828, 127.509, 127.265 and 127.133, rounding to
/// 129, 129, 128, 128, 128, 128, 127 and 127. Blocks 1 to 3 are DC
/// alone, so every other luminance sample is 128. 7.6.8 saturates
/// without change.
#[test]
fn intra_picture_with_one_ac_coefficient_pins_the_idct() -> Result<(), VideoError> {
    let picture: Vec<u8> = [
        header(true, true).as_slice(),
        // slice_start_code, slice_vertical_position 1
        &[0x00, 0x00, 0x01, 0x01],
        // quantiser_scale_code 00101, extra_bit_slice 0,
        // macroblock_address_increment 1, macroblock_type 1 (intra)
        &[0x2B],
        // block 0 '100' (size 0, DC 128), '11' '0' (run 0, level +1),
        // End of Block '10'
        &[0x9A],
        // block 1 '100' '10', block 2 '100'
        &[0x94],
        // block 2 '10', block 3 '100' '10', block 4 first bit '0'
        &[0xA4],
        // block 4 '0' '10', block 5 '00' '10', one zero bit of stuffing
        &[0x44],
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    // The eight column values of 7.5 for block 0.
    let columns = [129u8, 129, 128, 128, 128, 128, 127, 127];
    for (y, row) in frame.y.chunks_exact(16).enumerate() {
        for (x, &value) in row.iter().enumerate() {
            let expected = match (y < 8, columns.get(x)) {
                (true, Some(&column)) => column,
                _ => 128,
            };
            assert_eq!(
                value, expected,
                "row {y} column {x}: block 0 carries F[0][1] = 5, clause 7.5, the others DC alone"
            );
        }
    }
    assert!(plane_is(&frame.cb, 128), "the chroma blocks stay DC only");
    assert!(plane_is(&frame.cr, 128), "the chroma blocks stay DC only");
    Ok(())
}

/// An I macroblock whose four luminance blocks hold different DCs, with
/// dct_type 1, field DCT, and again with dct_type 0, frame DCT.
///
/// The sequence is interlaced, because 6.3.10 requires
/// frame_pred_frame_dct 1 in a progressive one, so 6.3.3 gives
/// mb_height = 2 * ((32 + 31) / 32) = 2 for a vertical_size of 32 and
/// the picture takes two slices. The second is a DC alone macroblock.
///
/// Working, per clause. 7.2.1 with half_range = 2 ^ (dct_dc_size - 1):
/// a differential at or above half_range is dct_diff itself, one below
/// is (differential + 1) - 2 * half_range. The luminance predictor
/// starts at 128. Block 0: size 3 '101', differential '101' = 5, at or
/// above 4, so dct_diff 5 and DC 133. Block 1: size 2 '01', differential
/// '10' = 2, at or above 2, so DC 135. Block 2: size 3 '101',
/// differential '001' = 1, below 4, so dct_diff (1 + 1) - 8 = -6 and
/// DC 129. Block 3: size 2 '01', differential '00' = 0, below 2, so
/// dct_diff (0 + 1) - 4 = -3 and DC 126. Each luminance block closes with
/// '10', and blocks 4 and 5 are '00' '10'. As in the first test, a DC
/// alone block decodes to its DC at every sample. 6.1.3 with Figure
/// 6-14: field DCT places blocks 0 and 1 on the top field lines, rows 0,
/// 2 to 14, columns 0 to 7 and 8 to 15, and blocks 2 and 3 on the bottom
/// field lines, rows 1, 3 to 15. Figure 6-13: frame DCT places blocks 0
/// and 1 at rows 0 to 7 and blocks 2 and 3 at rows 8 to 15. The two
/// placements differ at every odd row of the top half and every even row
/// of the bottom half, so a decoder that swaps them fails.
#[test]
fn dct_type_places_the_four_luma_blocks() -> Result<(), VideoError> {
    // Slice 2, macroblock row 1: quantiser_scale_code 00001,
    // extra_bit_slice 0, increment '1', macroblock_type '1', dct_type 0,
    // four luminance blocks '100' '10' and two chrominance '00' '10',
    // 37 bits and three zero bits of stuffing:
    // 00001011 01001010 01010010 10010001 00010000.
    let second_slice: [u8; 9] = [
        0x00, 0x00, 0x01, 0x02, // slice_start_code, slice_vertical_position 2
        0x0B, 0x4A, 0x52, 0x91, 0x10,
    ];
    // Field DCT, dct_type 1. The first slice's bits: 00001 0 1 1, then
    // dct_type 1, block 0 101 101 10, block 1 01 10 10, block 2
    // 101 001 10, block 3 01 00 10, block 4 00 10, block 5 00 10, 45 bits
    // and three zero bits of stuffing:
    // 00001011 11011011 00110101 01001100 10010001 00010000.
    let field: Vec<u8> = [
        header(false, false).as_slice(),
        // slice_start_code, slice_vertical_position 1
        &[0x00, 0x00, 0x01, 0x01],
        &[0x0B, 0xDB, 0x35, 0x4C, 0x91, 0x10],
        &second_slice,
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &field,
        &sequence(16, 32, false),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    assert_eq!(
        frame.height, 32,
        "two macroblock rows of an interlaced frame"
    );
    for (index, &value) in frame.y.iter().enumerate() {
        let y = index / 16;
        let x = index % 16;
        let expected: u8 = match (y / 16, y % 2, x / 8) {
            // Figure 6-14: the top field rows carry blocks 0 and 1, the
            // bottom field rows blocks 2 and 3.
            (0, 0, 0) => 133,
            (0, 0, _) => 135,
            (0, _, 0) => 129,
            (0, _, _) => 126,
            _ => 128,
        };
        assert_eq!(
            value, expected,
            "field DCT row {y} column {x}, Figure 6-14 with DCs 133, 135, 129, 126"
        );
    }
    assert!(plane_is(&frame.cb, 128), "the chroma blocks stay DC only");
    assert!(plane_is(&frame.cr, 128), "the chroma blocks stay DC only");

    // Frame DCT, dct_type 0, the same blocks. Only the dct_type bit, the
    // first of the second byte, changes: 01011011.
    let frame_dct: Vec<u8> = [
        header(false, false).as_slice(),
        &[0x00, 0x00, 0x01, 0x01],
        &[0x0B, 0x5B, 0x35, 0x4C, 0x91, 0x10],
        &second_slice,
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &frame_dct,
        &sequence(16, 32, false),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    for (index, &value) in frame.y.iter().enumerate() {
        let y = index / 16;
        let x = index % 16;
        let expected: u8 = match (y / 8, x / 8) {
            // Figure 6-13: blocks 0 and 1 hold rows 0 to 7 in order,
            // blocks 2 and 3 rows 8 to 15.
            (0, 0) => 133,
            (0, _) => 135,
            (1, 0) => 129,
            (1, _) => 126,
            _ => 128,
        };
        assert_eq!(
            value, expected,
            "frame DCT row {y} column {x}, Figure 6-13 with DCs 133, 135, 129, 126"
        );
    }
    Ok(())
}

/// A picture of two macroblock rows whose second slice starts with an
/// intra DC that decodes relative to the reset value of Table 7-2, not to
/// the previous slice's DC.
///
/// Working, per clause. 7.2.1: the DC predictors reset to Table 7-2's
/// value, 128 for 8 bit precision, at the start of every slice. Slice 1:
/// block 0 codes dct_dc_size_luminance '110' (size 4) and differential
/// '1101' = 13, at or above half_range 8, so dct_diff 13 and DC 141.
/// Blocks 1 to 3 code size 0, so they take the predictor as it stands,
/// 141 each. Slice 2: the predictors are reset, so block 0 codes size 3
/// '101' with differential '101' = 5, at or above 4, and decodes
/// 128 + 5 = 133, and blocks 1 to 3 take 133. A decoder that carries the
/// predictor across the slice boundary decodes slice 2 as 141 + 5 = 146
/// and fails.
#[test]
fn dc_predictors_reset_at_each_slice_start() -> Result<(), VideoError> {
    let picture: Vec<u8> = [
        header(true, false).as_slice(),
        // slice_start_code, slice_vertical_position 1
        &[0x00, 0x00, 0x01, 0x01],
        // quantiser_scale_code 00001, extra_bit_slice 0,
        // macroblock_address_increment 1, macroblock_type 1 (intra)
        &[0x0B],
        // block 0 '110' '1101' (+13, DC 141), End of Block first bit '1'
        &[0xDB],
        // block 0 End of Block second bit '0', block 1 '100' '10' (DC
        // 141), block 2 first two bits '10'
        &[0x4A],
        // block 2 '0' '10' (DC 141), block 3 '100' '10' (DC 141)
        &[0x52],
        // block 4 '00' '10', block 5 '00' '10'
        &[0x22],
        // slice_start_code, slice_vertical_position 2
        &[0x00, 0x00, 0x01, 0x02],
        &[0x0B],
        // block 0 '101' '101' (+5 from the reset predictor 128, DC 133),
        // End of Block '10'
        &[0xB6],
        // block 1 '100' '10' (DC 133), block 2 '100'
        &[0x94],
        // block 2 '10', block 3 '100' '10', block 4 first bit '0'
        &[0xA4],
        // block 4 '0' '10', block 5 '00' '10', one zero bit of stuffing
        &[0x44],
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 32, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    assert_eq!(frame.height, 32, "two macroblock rows of luminance");
    for (index, &value) in frame.y.iter().enumerate() {
        let y = index / 16;
        let x = index % 16;
        let expected: u8 = if y < 16 { 141 } else { 133 };
        assert_eq!(
            value, expected,
            "row {y} column {x}: the second slice starts from the reset predictor of Table 7-2"
        );
    }
    assert!(
        plane_is(&frame.cb, 128),
        "each slice resets the chrominance predictors to 128 as well"
    );
    assert!(plane_is(&frame.cr, 128), "as the red chrominance plane");
    Ok(())
}

/// A slice header that carries 6.2.4's optional block: slice_extension_flag
/// 1, intra_slice 1, slice_picture_id_enable 0, slice_picture_id 000000,
/// no extra_information_slice, and the closing extra_bit_slice 0. The
/// block is 9 bits plus the closing bit, and 6.3.16 says intra_slice,
/// slice_picture_id_enable and slice_picture_id are not used by the
/// decoding process, so the picture decodes exactly as the first test.
///
/// Bits after the slice start code: 00001 1 1 0 000000 0, then increment
/// '1', macroblock_type '1', four luminance blocks '100' '10' and two
/// chrominance '00' '10', 45 bits and three zero bits of stuffing:
/// 00001110 00000001 11001010 01010010 10010001 00010000. A parser that
/// reads one bit too many or too few after the block misaligns every
/// macroblock that follows.
#[test]
fn a_slice_extension_block_is_read_and_ignored() -> Result<(), VideoError> {
    let picture: Vec<u8> = [
        header(true, false).as_slice(),
        &[0x00, 0x00, 0x01, 0x01],
        &[0x0E, 0x01, 0xCA, 0x52, 0x91, 0x10],
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    assert!(
        plane_is(&frame.y, 128),
        "the luminance plane is uniform 128"
    );
    assert!(
        plane_is(&frame.cb, 128),
        "the blue chrominance plane is 128"
    );
    assert!(plane_is(&frame.cr, 128), "the red chrominance plane is 128");
    Ok(())
}

/// An I picture with concealment_motion_vectors 1, whose intra macroblock
/// codes a concealment vector before its blocks.
///
/// 6.3.17.1: in a frame picture an intra macroblock under
/// concealment_motion_vectors has no frame_motion_type, and the vector is
/// decoded as if it had indicated Frame-based, which Table 6-17 gives as
/// motion_vector_count 1, mv_format Frame and dmv 0. 6.2.5.2 then codes
/// no motion_vertical_field_select, because that needs mv_format Field.
/// 6.3.10: f_code[0][t] is coded for real here, so the extension carries
/// f_code[0][0] 1 and f_code[0][1] 1, and f_code 1 codes no
/// motion_residual, 6.2.5.2.1.
///
/// Bits after the slice start code: 00001 0 1 1, then motion_code[0][0][0]
/// '1' and motion_code[0][0][1] '1' (Table B.10, motion_code 0), the
/// marker_bit '1' of 6.2.5, four luminance blocks '100' '10' and two
/// chrominance '00' '10', 39 bits and one zero bit of stuffing:
/// 00001011 11110010 10010100 10100100 01000100. The concealment vector
/// takes part in no prediction of an I picture, so the samples are those
/// of the first test, 128 throughout. A parser that reads a field select
/// bit misaligns every block that follows.
#[test]
fn a_concealment_vector_is_parsed_as_a_frame_vector() -> Result<(), VideoError> {
    let mut picture_header = header(true, false);
    // extension_start_code_identifier 1000, f_code[0][0] 0001.
    if let Some(byte) = picture_header.get_mut(12) {
        *byte = 0x81;
    }
    // f_code[0][1] 0001, f_code[1][0] 1111.
    if let Some(byte) = picture_header.get_mut(13) {
        *byte = 0x1F;
    }
    // concealment_motion_vectors 1 in the flag byte.
    if let Some(byte) = picture_header.get_mut(15) {
        *byte |= 0b0010_0000;
    }
    let picture: Vec<u8> = [
        picture_header.as_slice(),
        &[0x00, 0x00, 0x01, 0x01],
        &[0x0B, 0xF2, 0x94, 0xA4, 0x44],
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    assert!(
        plane_is(&frame.y, 128),
        "the luminance plane is uniform 128"
    );
    assert!(
        plane_is(&frame.cb, 128),
        "the blue chrominance plane is 128"
    );
    assert!(plane_is(&frame.cr, 128), "the red chrominance plane is 128");
    Ok(())
}

/// Packs a bit string of 0 and 1, spaces ignored, into bytes, most
/// significant bit first, zero padded to a byte boundary. The padding is
/// the zero_bit stuffing of 5.2.3's next_start_code().
fn packed(pattern: &str) -> Vec<u8> {
    assert!(
        pattern
            .chars()
            .all(|character| matches!(character, '0' | '1' | ' ')),
        "a bit string holds only 0, 1 and spaces: {pattern}"
    );
    let bits: Vec<bool> = pattern
        .chars()
        .filter(|character| *character != ' ')
        .map(|character| character == '1')
        .collect();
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

/// The switches of the picture coding extension, 6.2.3.1, that the later
/// tests vary.
#[derive(Clone, Copy)]
struct Coding {
    /// intra_dc_precision, Table 6-13, 0 to 3.
    intra_dc_precision: u32,
    /// frame_pred_frame_dct, with progressive_frame and chroma_420_type
    /// set equal to it as in `header`.
    frame_pred_frame_dct: bool,
    /// q_scale_type, Table 7-6's column.
    q_scale_type: bool,
    /// intra_vlc_format, Table B.14 or B.15.
    intra_vlc_format: bool,
    /// alternate_scan, Figure 7-2 or 7-3.
    alternate_scan: bool,
}

/// The coding of the first tests: 8 bit DC, progressive, the linear
/// quantiser column, Table B.14 and the zigzag scan.
const PLAIN: Coding = Coding {
    intra_dc_precision: 0,
    frame_pred_frame_dct: true,
    q_scale_type: false,
    intra_vlc_format: false,
    alternate_scan: false,
};

/// picture_start_code and an I picture header, 6.2.3: temporal_reference
/// 0, picture_coding_type 001, vbv_delay 0, extra_bit_picture 0 and two
/// zero bits to the byte boundary, as in `header`.
const PICTURE_HEADER: [u8; 8] = [0x00, 0x00, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00];

/// extension_start_code, 6.2.3.1.
const EXTENSION: [u8; 4] = [0x00, 0x00, 0x01, 0xB5];

/// The picture coding extension of an I frame picture, 6.2.3.1, bits
/// after its start code: identifier 1000, the four f_codes 1111 that
/// 6.3.10 requires without concealment vectors, intra_dc_precision,
/// picture_structure 11, top_field_first 1, frame_pred_frame_dct,
/// concealment_motion_vectors 0, q_scale_type, intra_vlc_format,
/// alternate_scan, repeat_first_field 0, chroma_420_type, progressive_frame
/// and composite_display_flag 0. That is 34 bits, so six zero bits pad it
/// to five bytes.
fn coding_extension(coding: Coding) -> Vec<u8> {
    let bit = |flag: bool| if flag { "1" } else { "0" };
    let fpfd = bit(coding.frame_pred_frame_dct);
    let fields = format!(
        "1000 1111 1111 1111 1111 {:02b} 11 1 {fpfd} 0 {} {} {} 0 {fpfd} {fpfd} 0",
        coding.intra_dc_precision,
        bit(coding.q_scale_type),
        bit(coding.intra_vlc_format),
        bit(coding.alternate_scan),
    );
    [EXTENSION.as_slice(), &packed(&fields)].concat()
}

/// An I picture's header and coding extension.
fn i_picture(coding: Coding) -> Vec<u8> {
    [PICTURE_HEADER.as_slice(), &coding_extension(coding)].concat()
}

/// A slice, 6.2.4: slice_start_code with `vertical_position`, then the
/// packed bits of its header and macroblocks.
fn slice(vertical_position: u8, bits: &str) -> Vec<u8> {
    [
        [0x00, 0x00, 0x01, vertical_position].as_slice(),
        &packed(bits),
    ]
    .concat()
}

/// The bits of one intra macroblock of an I picture with
/// frame_pred_frame_dct 1 whose six blocks code the DC alone at the
/// predictor: increment '1', macroblock_type '1' (Table B.2, Intra), four
/// luminance blocks '100' (Table B.12, size 0) and two chrominance blocks
/// '00' (Table B.13, size 0), each closed by End of Block '10'
/// (Table B.14).
const DC_ONLY_MACROBLOCK: &str = "1 1 100 10 100 10 100 10 100 10 00 10 00 10";

/// The slice header bits of the later tests: quantiser_scale_code 00001
/// and extra_bit_slice 0.
const SLICE_HEADER: &str = "00001 0";

/// The luminance sample at column `x` and row `y` of a frame.
fn luma(frame: &Frame, x: usize, y: usize) -> Option<u8> {
    frame.y.get(y * frame.width + x).copied()
}

/// A picture two macroblocks wide and two high, 32 by 32 samples, whose
/// four macroblocks and both chrominance planes all carry distinct DCs, so
/// a decoder that strides a macroblock by the wrong width in either plane,
/// swaps Cb and Cr, or reads an absent dct_type as 1 fails.
///
/// Working, per clause. 7.2.1: the predictors start each slice at 128,
/// Table 7-2, and each block's DC is the predictor of its colour
/// component plus dct_diff, which then becomes the predictor, so the
/// predictor runs across the macroblocks of a slice. dct_diff is the
/// differential itself when at or above half_range = 2 ^ (size - 1), and
/// (differential + 1) - 2 * half_range below it.
///
/// Slice 1, row 0. Macroblock 0: block 0 size 4 '110' differential
/// '1000' = 8, at or above 8, DC 136. Block 1 size 0, 136. Block 2 size 3
/// '101' differential '100' = 4, at or above 4, DC 140. Block 3 size 0,
/// 140. Cb size 3 (Table B.13 '110') differential '100' = 4, DC 132. Cr
/// size 3 '110' differential '011' = 3, below 4, so (3 + 1) - 8 = -4 and
/// DC 124. Macroblock 1: block 0 from 140, size 5 '1110' differential
/// '01011' = 11, below 16, so 12 - 32 = -20 and DC 120, blocks 1 to 3
/// 120. Cb from 132 size 4 (Table B.13 '1110') '1000' = 8, DC 140. Cr
/// from 124 size 4 '1110' '0111' = 7, below 8, so 8 - 16 = -8 and DC 116.
///
/// Slice 2, row 1, predictors reset to 128. Macroblock 2: block 0 size 5
/// '1110' '10000' = 16, DC 144, blocks 1 to 3 144. Cb size 0 '00', 128.
/// Cr size 4 '1110' '1000' = 8, DC 136. Macroblock 3: block 0 from 144
/// size 6 '11110' '011111' = 31, below 32, so 32 - 64 = -32 and DC 112,
/// blocks 1 to 3 112. Cb from 128 size 4 '1110' '0111', -8, DC 120. Cr
/// from 136 size 4 '1110' '0111', -8, DC 128.
///
/// 7.4.1 and 7.5: a DC alone block of DC d reconstructs F[0][0] = 8 * d,
/// whose IDCT is d at every sample. 7.4.4's toggle of F[7][7] on the even
/// sum moves a sample by at most 1/4, so the rounding is unchanged.
/// Figure 6-13 with frame_pred_frame_dct 1, dct_type absent and 0 by
/// Table 6-19: blocks 0 and 1 are rows 0 to 7 and blocks 2 and 3 rows 8
/// to 15 of the macroblock. 6.1.3: macroblock (mb_x, mb_y) covers
/// luminance columns 16 * mb_x and rows 16 * mb_y onward and chrominance
/// columns 8 * mb_x and rows 8 * mb_y onward.
#[test]
fn a_two_by_two_macroblock_picture_places_every_block() -> Result<(), VideoError> {
    let picture: Vec<u8> = [
        i_picture(PLAIN).as_slice(),
        &slice(
            1,
            &format!(
                "{SLICE_HEADER} \
                 1 1 110 1000 10 100 10 101 100 10 100 10 110 100 10 110 011 10 \
                 1 1 1110 01011 10 100 10 100 10 100 10 1110 1000 10 1110 0111 10"
            ),
        ),
        &slice(
            2,
            &format!(
                "{SLICE_HEADER} \
                 1 1 1110 10000 10 100 10 100 10 100 10 00 10 1110 1000 10 \
                 1 1 11110 011111 10 100 10 100 10 100 10 1110 0111 10 1110 0111 10"
            ),
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(32, 32, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    assert_eq!(
        (frame.width, frame.height),
        (32, 32),
        "two by two macroblocks"
    );
    for y in 0..32 {
        for x in 0..32 {
            let expected = match (y / 16, x / 16) {
                (0, 0) if y < 8 => 136,
                (0, 0) => 140,
                (0, _) => 120,
                (_, 0) => 144,
                _ => 112,
            };
            assert_eq!(
                luma(&frame, x, y),
                Some(expected),
                "luminance row {y} column {x}, 6.1.3 placement and Figure 6-13"
            );
        }
    }
    for (index, (&cb, &cr)) in frame.cb.iter().zip(frame.cr.iter()).enumerate() {
        let (y, x) = (index / 16, index % 16);
        let (expected_cb, expected_cr) = match (y / 8, x / 8) {
            (0, 0) => (132, 124),
            (0, _) => (140, 116),
            (_, 0) => (128, 136),
            _ => (120, 128),
        };
        assert_eq!(
            (cb, cr),
            (expected_cb, expected_cr),
            "chrominance row {y} column {x}: block 4 is Cb and block 5 is Cr, Table 7-1"
        );
    }
    Ok(())
}

/// Samples beyond the 8 bit range saturate at both bounds, Annex A's
/// saturate() to -256 through 255 and then 7.6.8's to 0 through 255.
///
/// q_scale_type 1 and quantiser_scale_code 5 give quantiser_scale 5,
/// Table 7-6. Block 0: size 7 (Table B.12 '1111 10') differential
/// '1111111' = 127, at or above 64, so DC 128 + 127 = 255, then '11' '0'
/// (Table B.14 Note 4, run 0, level +1) and End of Block. Block 1: from
/// 255, size 8 '1111 110' differential '00000000' = 0, below 128, so
/// (0 + 1) - 256 = -255 and DC 0, then '0010 1' '0' (run 0, level +3) and
/// End of Block. Blocks 2 and 3 code size 0, DC 0, and the chrominance
/// blocks size 0, 128.
///
/// Working. Block 0: F[0][0] = 8 * 255 = 2040 and F[0][1] = 2 * 1 * 16 *
/// 5 / 32 = 5, 7.4.2.3 with the default W[0][1] of 16. The sum 2045 is
/// odd, so 7.4.4 changes nothing. f(y, x) = 255 + 1/4 * C(0) * C(1) * 5 *
/// cos((2x + 1) pi / 16) = 255 + 0.88388 * cos((2x + 1) pi / 16), so
/// columns 0 to 7 are 255.867, 255.735, 255.491, 255.172, 254.828,
/// 254.509, 254.265 and 254.133. Rounded they are 256, 256, 255, 255,
/// 255, 255, 254 and 254, and the first two saturate to 255. Block 1:
/// F[0][1] = 2 * 3 * 16 * 5 / 32 = 15, the sum 15 is odd, and f =
/// 2.65165 * cos((2x + 1) pi / 16) gives 2.601, 2.205, 1.473, 0.517,
/// minus 0.517, minus 1.473, minus 2.205 and minus 2.601, rounded half
/// away from zero to 3, 2, 1, 1, minus 1, minus 1, minus 2 and minus 3,
/// of which the last four saturate to 0.
#[test]
fn samples_saturate_at_both_bounds() -> Result<(), VideoError> {
    let coding = Coding {
        q_scale_type: true,
        ..PLAIN
    };
    let picture: Vec<u8> = [
        i_picture(coding).as_slice(),
        &slice(
            1,
            "00101 0 1 1 \
             111110 1111111 11 0 10 \
             1111110 00000000 0010 1 0 10 \
             100 10 100 10 00 10 00 10",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    let block_0 = [255u8, 255, 255, 255, 255, 255, 254, 254];
    let block_1 = [3u8, 2, 1, 1, 0, 0, 0, 0];
    for y in 0..16 {
        for x in 0..16 {
            let expected = match (y < 8, x < 8) {
                (true, true) => block_0.get(x).copied(),
                (true, false) => block_1.get(x - 8).copied(),
                _ => Some(0),
            };
            assert_eq!(
                luma(&frame, x, y),
                expected,
                "row {y} column {x}, saturated by Annex A and 7.6.8"
            );
        }
    }
    Ok(())
}

/// A macroblock_type of '01', Table B.2's Intra with Quant, carries a
/// quantiser_scale_code that replaces the slice's for this macroblock,
/// 6.3.17.1 with 6.3.16.
///
/// q_scale_type 1. The slice codes quantiser_scale_code 00001, scale 1 by
/// Table 7-6, and the macroblock codes 00101, scale 5. Block 0 codes DC
/// size 0 and '11' '0', run 0 level +1. 7.4.2.3: F[0][1] = 2 * 16 * 5 /
/// 32 = 5, and the sum 1029 is odd, so the columns are those of
/// `intra_picture_with_one_ac_coefficient_pins_the_idct`, 129, 129, 128,
/// 128, 128, 128, 127 and 127. With the slice's scale of 1 the
/// coefficient would be 2 * 16 / 32 = 1 and every column would round to
/// 128.
#[test]
fn a_macroblock_quantiser_scale_code_replaces_the_slice_one() -> Result<(), VideoError> {
    let coding = Coding {
        q_scale_type: true,
        ..PLAIN
    };
    let picture: Vec<u8> = [
        i_picture(coding).as_slice(),
        &slice(
            1,
            "00001 0 1 01 00101 100 11 0 10 100 10 100 10 100 10 00 10 00 10",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    let columns = [129u8, 129, 128, 128, 128, 128, 127, 127];
    for x in 0..8 {
        assert_eq!(
            luma(&frame, x, 3),
            columns.get(x).copied(),
            "column {x}: the macroblock's quantiser_scale_code of 5 holds"
        );
    }
    Ok(())
}

/// intra_vlc_format 1 reads the intra AC coefficients through Table B.15,
/// Table 7-3. There End of Block is '0110' and run 0 level 1 is '10s'.
///
/// q_scale_type 1, quantiser_scale_code 5, scale 5. Block 0 codes DC size
/// 0, then '10' '0', run 0 level +1, then '0110'. Every other block
/// closes with '0110'. F[0][1] = 5 as in the macroblock quantiser test,
/// so columns 0 to 7 of block 0 are 129, 129, 128, 128, 128, 128, 127 and
/// 127. Read through Table B.14 the '10' would be End of Block and the
/// stream would misparse.
#[test]
fn intra_vlc_format_one_reads_table_b15() -> Result<(), VideoError> {
    let coding = Coding {
        q_scale_type: true,
        intra_vlc_format: true,
        ..PLAIN
    };
    let picture: Vec<u8> = [
        i_picture(coding).as_slice(),
        &slice(
            1,
            "00101 0 1 1 100 10 0 0110 100 0110 100 0110 100 0110 00 0110 00 0110",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    let columns = [129u8, 129, 128, 128, 128, 128, 127, 127];
    for x in 0..8 {
        assert_eq!(
            luma(&frame, x, 0),
            columns.get(x).copied(),
            "column {x}, a Table B.15 coefficient"
        );
    }
    assert!(plane_is(&frame.cb, 128), "the chroma blocks stay DC only");
    Ok(())
}

/// alternate_scan 1 places scan position 1 at Figure 7-3's scan[1][1][0],
/// row 1 column 0, where the zigzag scan of Figure 7-2 puts it at row 0
/// column 1.
///
/// q_scale_type 1, scale 5, one coefficient '11' '0' at scan position 1.
/// W[1][0] of the default intra matrix is 16, so F[1][0] = 5 and 7.5
/// gives f(y, x) = 128 + 0.88388 * cos((2y + 1) pi / 16): rows 0 to 7 of
/// block 0 are 129, 129, 128, 128, 128, 128, 127 and 127 and every column
/// of a row is equal. The zigzag scan would vary the columns instead.
#[test]
fn alternate_scan_one_places_the_coefficient_by_figure_7_3() -> Result<(), VideoError> {
    let coding = Coding {
        q_scale_type: true,
        alternate_scan: true,
        ..PLAIN
    };
    let picture: Vec<u8> = [
        i_picture(coding).as_slice(),
        &slice(
            1,
            "00101 0 1 1 100 11 0 10 100 10 100 10 100 10 00 10 00 10",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    let rows = [129u8, 129, 128, 128, 128, 128, 127, 127];
    for y in 0..8 {
        for x in 0..8 {
            assert_eq!(
                luma(&frame, x, y),
                rows.get(y).copied(),
                "row {y} column {x}, Figure 7-3"
            );
        }
    }
    Ok(())
}

/// intra_dc_precision 1, 9 bits, resets the DC predictors to 256, Table
/// 7-2, and multiplies the DC by intra_dc_mult 4, Table 7-4.
///
/// Block 0 codes size 2 '01' differential '10' = 2, at or above 2, so
/// QFS[0] = 258, and blocks 1 to 3 size 0 keep 258. 7.4.1: F[0][0] = 4 *
/// 258 = 1032, and the IDCT gives 1032 / 8 = 129 at every sample. The
/// chrominance blocks code size 0, 256, so 4 * 256 / 8 = 128. With the
/// 8 bit multiplier of 8 the luminance would be 258 and saturate to 255.
#[test]
fn intra_dc_precision_one_takes_the_multiplier_4() -> Result<(), VideoError> {
    let coding = Coding {
        intra_dc_precision: 1,
        ..PLAIN
    };
    let picture: Vec<u8> = [
        i_picture(coding).as_slice(),
        &slice(1, "00001 0 1 1 01 10 10 100 10 100 10 100 10 00 10 00 10"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    assert!(plane_is(&frame.y, 129), "4 * 258 / 8 = 129, Table 7-4");
    assert!(plane_is(&frame.cb, 128), "4 * 256 / 8 = 128");
    assert!(plane_is(&frame.cr, 128), "4 * 256 / 8 = 128");
    Ok(())
}

/// An interlaced sequence takes 6.3.3's frame picture formula, mb_height
/// = 2 * ((vertical_size + 31) / 32). For a vertical_size of 48 that is
/// 2 * (79 / 32) = 4 macroblock rows, where the progressive formula
/// (48 + 15) / 16 gives 3. So the picture holds four slices, and the
/// fourth, slice_vertical_position 4, lies inside it.
///
/// Each slice is one DC alone macroblock with frame_pred_frame_dct 0, so
/// dct_type '0' follows macroblock_type, 6.2.5.1.
#[test]
fn an_interlaced_frame_takes_the_frame_mb_height() -> Result<(), VideoError> {
    let coding = Coding {
        frame_pred_frame_dct: false,
        ..PLAIN
    };
    let macroblock = format!("{SLICE_HEADER} 1 1 0 100 10 100 10 100 10 100 10 00 10 00 10");
    let picture: Vec<u8> = [
        i_picture(coding).as_slice(),
        &slice(1, &macroblock),
        &slice(2, &macroblock),
        &slice(3, &macroblock),
        &slice(4, &macroblock),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 48, false),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    assert_eq!(frame.height, 64, "four macroblock rows, 6.3.3");
    assert!(plane_is(&frame.y, 128), "every row decoded");
    Ok(())
}

/// The variable length fields of the headers that decoding discards still
/// set the position of everything after them: extra_information_picture,
/// 02/2000's name for the 8 bits per extra_bit_picture of 1 that 02/2012
/// calls content_description_data(), 6.2.3, the 20 bits of the composite
/// display fields, 6.2.3.1, and extra_information_slice, 8 bits per
/// extra_bit_slice of 1, 6.2.4.
///
/// Picture header bits after its start code: temporal_reference 10 zero
/// bits, picture_coding_type 001, vbv_delay 16 zero bits, extra_bit_picture
/// 1, the eight content_description_data() bits 00000001,
/// extra_bit_picture 0, 39 bits and
/// one zero bit to five bytes. A reader of 7 payload bits would take the
/// payload's last 1 as another extra_bit_picture.
///
/// The coding extension sets composite_display_flag 1 and codes v_axis 1,
/// field_sequence 101, sub_carrier 1, burst_amplitude 1010101 and
/// sub_carrier_phase 10101010, 34 + 20 = 54 bits and two zero bits to
/// seven bytes. A parser that skipped those 20 bits would look for the
/// next start code two bytes early, inside them.
///
/// The slice header: quantiser_scale_code 00001, slice_extension_flag 1,
/// intra_slice 0, slice_picture_id_enable 0, slice_picture_id 000000,
/// extra_bit_slice 1, extra_information_slice 00000001, extra_bit_slice 0,
/// then one DC alone macroblock. A reader of 7 bits would take the last 1
/// as another extra_bit_slice and misalign the macroblock. Read right,
/// every sample is 128 as in the first test.
#[test]
fn discarded_header_fields_keep_their_widths() -> Result<(), VideoError> {
    let picture: Vec<u8> = [
        [0x00, 0x00, 0x01, 0x00].as_slice(),
        &packed("0000000000 001 0000000000000000 1 00000001 0"),
        &EXTENSION,
        &packed(
            "1000 1111 1111 1111 1111 00 11 1 1 0 0 0 0 0 1 1 1 \
             1 101 1 1010101 10101010",
        ),
        &slice(
            1,
            &format!("00001 1 0 0 000000 1 00000001 0 {DC_ONLY_MACROBLOCK}"),
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    assert!(plane_is(&frame.y, 128), "the luminance plane is 128");
    assert!(
        plane_is(&frame.cb, 128),
        "the blue chrominance plane is 128"
    );
    Ok(())
}

/// The bits of a quant_matrix_extension, 6.2.3.2, that downloads one
/// intra matrix: identifier 0011, load_intra_quantiser_matrix 1, the 64
/// entries of `download` in bitstream order, and the three other load
/// flags 0. That is 4 + 1 + 512 + 3 = 520 bits, 65 whole bytes.
fn intra_matrix_extension(download: &[u8; 64]) -> Vec<u8> {
    let mut bits = String::from("0011 1");
    for entry in download {
        bits.push_str(&format!(" {entry:08b}"));
    }
    bits.push_str(" 0 0 0");
    [EXTENSION.as_slice(), &packed(&bits)].concat()
}

/// The download of the matrix tests: entry 0 is 8, which 6.3.11 requires
/// of an intra matrix, entry 2 is 48, and every other entry is 16.
fn download_with_entry_2_of_48() -> [u8; 64] {
    let mut download = [16u8; 64];
    if let Some(entry) = download.get_mut(0) {
        *entry = 8;
    }
    if let Some(entry) = download.get_mut(2) {
        *entry = 48;
    }
    download
}

/// The slice of the matrix tests, q_scale_type 1: quantiser_scale_code
/// 00101, scale 5, extra_bit_slice 0, increment '1', macroblock_type '1',
/// block 0 with DC size 0 and '011' '0' (Table B.14, run 1, level +1),
/// which skips scan position 1 and places the coefficient at position 2,
/// then End of Block, and five DC alone blocks.
const SCAN_POSITION_2_SLICE: &str = "00101 0 1 1 100 011 0 10 100 10 100 10 100 10 00 10 00 10";

/// 7.3.1: a downloaded matrix is in the zigzag order, and W[v][u] =
/// W'[scan[0][v][u]]. Figure 7-2's scan[0][1][0] is 2, so the entry 48 at
/// bitstream position 2 is W[1][0], and every raster position but 0 and 8
/// holds 16.
///
/// The coefficient sits at scan position 2 of the zigzag scan, also row 1
/// column 0. 7.4.2.3: F[1][0] = 2 * 1 * 48 * 5 / 32 = 15, the sum 1039 is
/// odd so 7.4.4 changes nothing, and 7.5 gives f(y, x) = 128 + 2.65165 *
/// cos((2y + 1) pi / 16): 130.601, 130.205, 129.473, 128.517, 127.483,
/// 126.527, 125.795 and 125.399 for rows 0 to 7, rounding to 131, 130,
/// 129, 129, 127, 127, 126 and 125, equal across each row. Stored in
/// bitstream order instead, W[1][0] would be entry 8, 16, and F[1][0]
/// would be 5.
///
/// The second picture carries no quant matrix extension. 6.3.11 says a
/// downloaded matrix replaces the previous values and only a
/// sequence_header_code resets them, so the second picture decodes with
/// the same matrix and the same samples. Its first decode, from the
/// defaults, has W[1][0] = 16, F[1][0] = 5, and rows 129, 129, 128, 128,
/// 128, 128, 127 and 127.
#[test]
fn a_downloaded_matrix_is_zigzag_ordered_and_outlives_its_picture() -> Result<(), VideoError> {
    let coding = Coding {
        q_scale_type: true,
        ..PLAIN
    };
    let download = download_with_entry_2_of_48();
    let first: Vec<u8> = [
        i_picture(coding).as_slice(),
        &intra_matrix_extension(&download),
        &slice(1, SCAN_POSITION_2_SLICE),
        &SEQUENCE_END,
    ]
    .concat();
    let second: Vec<u8> = [
        i_picture(coding).as_slice(),
        &slice(1, SCAN_POSITION_2_SLICE),
        &SEQUENCE_END,
    ]
    .concat();
    let loaded_rows = [131u8, 130, 129, 129, 127, 127, 126, 125];
    let default_rows = [129u8, 129, 128, 128, 128, 128, 127, 127];

    let mut defaults = QuantMatrices::defaults();
    let frame = decode_picture(&second, &sequence(16, 16, true), &mut defaults, None, None)?;
    for y in 0..8 {
        assert_eq!(
            luma(&frame, 5, y),
            default_rows.get(y).copied(),
            "row {y} from the default W[1][0] of 16"
        );
    }

    let mut matrices = QuantMatrices::defaults();
    let frame = decode_picture(&first, &sequence(16, 16, true), &mut matrices, None, None)?;
    for y in 0..8 {
        for x in 0..8 {
            assert_eq!(
                luma(&frame, x, y),
                loaded_rows.get(y).copied(),
                "row {y} column {x} from the downloaded W[1][0] of 48, 7.3.1"
            );
        }
    }
    for (position, &weight) in matrices.intra().iter().enumerate() {
        let expected = match position {
            0 => 8,
            8 => 48,
            _ => 16,
        };
        assert_eq!(
            weight, expected,
            "raster position {position} of the downloaded intra matrix, 7.3.1"
        );
    }
    assert_eq!(
        matrices.chroma_intra(),
        matrices.intra(),
        "6.3.11: the downloaded intra values serve the chroma intra matrix too"
    );
    assert_eq!(
        matrices.non_intra(),
        &[16; 64],
        "load_non_intra_quantiser_matrix 0 leaves the non intra matrix unchanged"
    );

    let frame = decode_picture(&second, &sequence(16, 16, true), &mut matrices, None, None)?;
    for y in 0..8 {
        assert_eq!(
            luma(&frame, 5, y),
            loaded_rows.get(y).copied(),
            "row {y} of the second picture, still from the downloaded matrix, 6.3.11"
        );
    }
    Ok(())
}

/// A sequence header's downloaded matrix follows the same rule of 7.3.1,
/// and its other matrices are the defaults of 6.3.11, which a
/// sequence_header_code resets.
#[test]
fn a_sequence_header_matrix_is_zigzag_ordered() -> Result<(), VideoError> {
    let download = download_with_entry_2_of_48();
    let matrices = QuantMatrices::from_sequence_header(Some(&download), None)?;
    assert_eq!(
        matrices.intra().get(8),
        Some(&48),
        "bitstream entry 2 is W[1][0], raster position 8"
    );
    assert_eq!(
        matrices.intra().get(2),
        Some(&16),
        "raster position 2 is bitstream entry 5, 16"
    );
    assert_eq!(
        matrices.chroma_intra(),
        matrices.intra(),
        "6.3.11: a sequence header's intra download serves the chroma intra matrix too"
    );
    assert_eq!(
        matrices.non_intra(),
        QuantMatrices::defaults().non_intra(),
        "no non intra download leaves the default"
    );
    let matrices = QuantMatrices::from_sequence_header(None, Some(&download))?;
    assert_eq!(
        matrices.non_intra().get(8),
        Some(&48),
        "a non intra download takes the same zigzag order"
    );
    assert_eq!(
        matrices.chroma_non_intra(),
        matrices.non_intra(),
        "6.3.11: a sequence header's non intra download serves the chroma non intra matrix too"
    );
    assert_eq!(
        matrices.intra(),
        QuantMatrices::defaults().intra(),
        "no intra download leaves the default intra matrix"
    );
    Ok(())
}

/// Two slices in one macroblock row, 6.3.16: slices may start anywhere,
/// and both carry slice_vertical_position 1. 6.3.17: at the start of a
/// slice previous_macroblock_address is mb_row * mb_width - 1, so the
/// second slice's increment of 2, Table B.1 '011', addresses macroblock 1,
/// and that is no skipped macroblock, which 6.3.17 counts only after the
/// start of a slice.
///
/// The picture is 32 by 16, two macroblocks. Slice 1 codes macroblock 0
/// with block 0 at size 4 '110' differential '1000', DC 136, and blocks 1
/// to 3 at 136. Slice 2 resets the predictors, 7.2.1, and codes
/// macroblock 1 with block 0 at size 4 '110' differential '0111' = 7,
/// below 8, so 8 - 16 = -8 and DC 120.
#[test]
fn a_second_slice_in_a_row_starts_mid_row() -> Result<(), VideoError> {
    let picture: Vec<u8> = [
        i_picture(PLAIN).as_slice(),
        &slice(
            1,
            &format!("{SLICE_HEADER} 1 1 110 1000 10 100 10 100 10 100 10 00 10 00 10"),
        ),
        &slice(
            1,
            &format!("{SLICE_HEADER} 011 1 110 0111 10 100 10 100 10 100 10 00 10 00 10"),
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(32, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    for y in 0..16 {
        for x in 0..32 {
            let expected = if x < 16 { 136 } else { 120 };
            assert_eq!(
                luma(&frame, x, y),
                Some(expected),
                "row {y} column {x}: macroblock 1 from the second slice"
            );
        }
    }
    Ok(())
}

/// A slice that starts mid row and runs on. The picture is 48 by 32,
/// three macroblocks a row. Row 0 is one slice of three DC alone
/// macroblocks. Row 1 is two slices: the first codes macroblock 3, column
/// 0, with increment '1', and the second opens with increment 2 '011',
/// macroblock 3 * 1 - 1 + 2 = 4, column 1, and continues with increment
/// '1' to macroblock 5. The second slice's block 0 codes size 4 '110'
/// differential '1000', DC 136, so columns 1 and 2 of row 1 are 136 (the
/// predictor carries to macroblock 5, whose blocks code size 0), and
/// every other macroblock is 128.
#[test]
fn a_slice_starting_mid_row_runs_to_the_row_end() -> Result<(), VideoError> {
    let picture: Vec<u8> = [
        i_picture(PLAIN).as_slice(),
        &slice(
            1,
            &format!(
                "{SLICE_HEADER} {DC_ONLY_MACROBLOCK} {DC_ONLY_MACROBLOCK} {DC_ONLY_MACROBLOCK}"
            ),
        ),
        &slice(2, &format!("{SLICE_HEADER} {DC_ONLY_MACROBLOCK}")),
        &slice(
            2,
            &format!(
                "{SLICE_HEADER} 011 1 110 1000 10 100 10 100 10 100 10 00 10 00 10 \
                 {DC_ONLY_MACROBLOCK}"
            ),
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 32, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    for y in 0..32 {
        for x in 0..48 {
            let expected = if y >= 16 && x >= 16 { 136 } else { 128 };
            assert_eq!(luma(&frame, x, y), Some(expected), "row {y} column {x}");
        }
    }
    Ok(())
}

/// user_data may follow the picture coding extension, 6.2.2's
/// extension_and_user_data(2), and plays no part in decoding, 6.2.2.2.2.
/// The user data here is the two bytes 41 42, then the slice. The picture
/// decodes as the first test, 128 throughout.
#[test]
fn user_data_after_the_coding_extension_is_skipped() -> Result<(), VideoError> {
    let picture: Vec<u8> = [
        i_picture(PLAIN).as_slice(),
        &[0x00, 0x00, 0x01, 0xB2, 0x41, 0x42],
        &slice(1, &format!("{SLICE_HEADER} {DC_ONLY_MACROBLOCK}")),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    assert!(plane_is(&frame.y, 128), "the luminance plane is 128");
    assert!(
        plane_is(&frame.cb, 128),
        "the blue chrominance plane is 128"
    );
    Ok(())
}

/// 5.2.3's next_start_code() permits any number of zero stuffing bytes
/// before a start code. Here one zero byte stands before the picture
/// coding extension, two before the first slice and one before the
/// second, on a picture of two macroblock rows. Every macroblock is DC
/// alone, 128.
#[test]
fn zero_stuffing_before_start_codes_is_skipped() -> Result<(), VideoError> {
    let picture: Vec<u8> = [
        PICTURE_HEADER.as_slice(),
        &[0x00],
        &coding_extension(PLAIN),
        &[0x00, 0x00],
        &slice(1, &format!("{SLICE_HEADER} {DC_ONLY_MACROBLOCK}")),
        &[0x00],
        &slice(2, &format!("{SLICE_HEADER} {DC_ONLY_MACROBLOCK}")),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 32, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    assert!(plane_is(&frame.y, 128), "the luminance plane is 128");
    Ok(())
}

/// The bits of a quant_matrix_extension that downloads one non intra
/// matrix: identifier 0011, load_intra_quantiser_matrix 0,
/// load_non_intra_quantiser_matrix 1, the 64 entries, and the two chroma
/// load flags 0, 4 + 2 + 512 + 2 = 520 bits, 65 whole bytes.
fn non_intra_matrix_extension(download: &[u8; 64]) -> Vec<u8> {
    let mut bits = String::from("0011 0 1");
    for entry in download {
        bits.push_str(&format!(" {entry:08b}"));
    }
    bits.push_str(" 0 0");
    [EXTENSION.as_slice(), &packed(&bits)].concat()
}

/// A downloaded non intra matrix replaces the non intra matrix alone,
/// 6.3.11, and an intra macroblock reads the intra matrix, 7.4.2.1 with
/// Table 7-5. The download is that of the intra tests, entry 2 of 48, so
/// non_intra()[8] becomes 48 by 7.3.1 and so does the chroma non intra
/// matrix, which a non intra download serves too. The intra matrix keeps
/// its default W[1][0] of 16, so the coefficient at scan position 2 is
/// F[1][0] = 2 * 1 * 16 * 5 / 32 = 5 and rows 0 to 7 are 129, 129, 128,
/// 128, 128, 128, 127 and 127, as in the matrix test's default decode. A
/// decoder that loaded the non intra download into the intra matrix would
/// give the rows 131 to 125 of that test instead.
#[test]
fn a_non_intra_download_leaves_the_intra_matrix() -> Result<(), VideoError> {
    let coding = Coding {
        q_scale_type: true,
        ..PLAIN
    };
    let download = download_with_entry_2_of_48();
    let picture: Vec<u8> = [
        i_picture(coding).as_slice(),
        &non_intra_matrix_extension(&download),
        &slice(1, SCAN_POSITION_2_SLICE),
        &SEQUENCE_END,
    ]
    .concat();
    let mut matrices = QuantMatrices::defaults();
    let frame = decode_picture(&picture, &sequence(16, 16, true), &mut matrices, None, None)?;
    let rows = [129u8, 129, 128, 128, 128, 128, 127, 127];
    for y in 0..8 {
        assert_eq!(
            luma(&frame, 0, y),
            rows.get(y).copied(),
            "row {y} from the default intra W[1][0] of 16"
        );
    }
    assert_eq!(
        matrices.non_intra().get(8),
        Some(&48),
        "W[1][0] of the non intra matrix, 7.3.1"
    );
    assert_eq!(
        matrices.non_intra().get(2),
        Some(&16),
        "raster position 2 is entry 5"
    );
    assert_eq!(
        matrices.chroma_non_intra(),
        matrices.non_intra(),
        "6.3.11: the non intra values serve the chroma non intra matrix too"
    );
    assert_eq!(
        matrices.intra(),
        QuantMatrices::defaults().intra(),
        "load_intra_quantiser_matrix 0 leaves the intra matrix unchanged"
    );
    assert_eq!(
        matrices.chroma_intra(),
        QuantMatrices::defaults().chroma_intra(),
        "and the chroma intra matrix with it"
    );
    Ok(())
}

/// A copyright_extension, 6.2.3.6 and Table 6-2's identifier 0100, stands
/// before the quant matrix extension. extension_data(2) allows either in
/// any order, and the copyright extension plays no part in decoding, so
/// it is skipped to the next start code and the matrix after it still
/// loads. Bits after the start code: identifier 0100, copyright_flag 1,
/// copyright_identifier 00000001, original_or_copy 1, reserved 0000000,
/// marker_bit 1, copyright_number_1 of 20 bits 0001 0010 0011 0100 0101,
/// marker_bit 1, copyright_number_2 of 22 bits, marker_bit 1 and
/// copyright_number_3 of 22 bits, 88 bits or 11 bytes. The samples are
/// those of the downloaded matrix test, rows 131, 130, 129, 129, 127,
/// 127, 126 and 125.
#[test]
fn a_copyright_extension_before_the_slices_is_skipped() -> Result<(), VideoError> {
    let coding = Coding {
        q_scale_type: true,
        ..PLAIN
    };
    let copyright = [
        EXTENSION.as_slice(),
        &packed(
            "0100 1 00000001 1 0000000 1 0001 0010 0011 0100 0101 1 \
             01 0110 0111 1000 1001 1010 1 10 1011 1100 1101 1110 1111",
        ),
    ]
    .concat();
    let picture: Vec<u8> = [
        i_picture(coding).as_slice(),
        &copyright,
        &intra_matrix_extension(&download_with_entry_2_of_48()),
        &slice(1, SCAN_POSITION_2_SLICE),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    let rows = [131u8, 130, 129, 129, 127, 127, 126, 125];
    for y in 0..8 {
        assert_eq!(
            luma(&frame, 3, y),
            rows.get(y).copied(),
            "row {y} from the matrix after the copyright extension"
        );
    }
    Ok(())
}

/// Zero stuffing after a quant matrix extension, 5.2.3: two zero bytes
/// stand between the extension's last matrix byte and the slice start
/// code. The samples are those of the downloaded matrix test.
#[test]
fn zero_stuffing_after_a_quant_matrix_extension_is_skipped() -> Result<(), VideoError> {
    let coding = Coding {
        q_scale_type: true,
        ..PLAIN
    };
    let picture: Vec<u8> = [
        i_picture(coding).as_slice(),
        &intra_matrix_extension(&download_with_entry_2_of_48()),
        &[0x00, 0x00],
        &slice(1, SCAN_POSITION_2_SLICE),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    let rows = [131u8, 130, 129, 129, 127, 127, 126, 125];
    for y in 0..8 {
        assert_eq!(
            luma(&frame, 0, y),
            rows.get(y).copied(),
            "row {y} after the stuffing"
        );
    }
    Ok(())
}

/// A mid row slice whose first macroblock needs macroblock_escape, 6.2.5
/// and 6.3.17: each '0000 0001 000' adds 33 to the increment that
/// follows. The picture is 560 by 16, 35 macroblocks in one row. Slice 1
/// codes macroblocks 0 to 33. Slice 2, in the same row, codes one escape
/// and then '011', increment 33 + 2 = 35, so its first macroblock is
/// 0 * 35 - 1 + 35 = 34, the last of the row. Its block 0 codes size 4
/// '110' differential '1000', DC 136, and its other blocks size 0, so
/// columns 544 to 559 are 136 and every other sample is 128. An escape
/// worth 32 would address macroblock 33 again, which slice 1 covered.
#[test]
fn a_mid_row_slice_opens_with_a_macroblock_escape() -> Result<(), VideoError> {
    let mut first = String::from(SLICE_HEADER);
    for _ in 0..34 {
        first.push(' ');
        first.push_str(DC_ONLY_MACROBLOCK);
    }
    let picture: Vec<u8> = [
        i_picture(PLAIN).as_slice(),
        &slice(1, &first),
        &slice(
            1,
            &format!(
                "{SLICE_HEADER} 0000 0001 000 011 1 110 1000 10 100 10 100 10 100 10 00 10 00 10"
            ),
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(560, 16, true),
        &mut QuantMatrices::defaults(),
        None,
        None,
    )?;
    for y in 0..16 {
        for x in 0..560 {
            let expected = if x >= 544 { 136 } else { 128 };
            assert_eq!(luma(&frame, x, y), Some(expected), "row {y} column {x}");
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Slice 4b1: P frame pictures with frame-based forward prediction.
// ---------------------------------------------------------------------------

/// picture_start_code and a P picture header, 6.2.3: temporal_reference 0,
/// picture_coding_type 010, vbv_delay 0, full_pel_forward_vector 0,
/// forward_f_code 111 as 6.3.10 requires, extra_bit_picture 0 and two
/// zero bits to the byte boundary.
const P_PICTURE_HEADER: [u8; 9] = [0x00, 0x00, 0x01, 0x00, 0x00, 0x10, 0x00, 0x03, 0x80];

/// The picture coding extension of a P frame picture, 6.2.3.1, as
/// `coding_extension`, with the forward f_codes the motion vectors decode
/// with and the backward f_codes 1111, 15, that 6.3.10 requires of a P
/// picture.
fn p_coding_extension(coding: Coding, forward_horizontal: u32, forward_vertical: u32) -> Vec<u8> {
    let bit = |flag: bool| if flag { "1" } else { "0" };
    let fpfd = bit(coding.frame_pred_frame_dct);
    let fields = format!(
        "1000 {forward_horizontal:04b} {forward_vertical:04b} 1111 1111 {:02b} 11 1 {fpfd} 0 {} {} {} 0 {fpfd} {fpfd} 0",
        coding.intra_dc_precision,
        bit(coding.q_scale_type),
        bit(coding.intra_vlc_format),
        bit(coding.alternate_scan),
    );
    [EXTENSION.as_slice(), &packed(&fields)].concat()
}

/// A P picture's header and coding extension.
fn p_picture(coding: Coding, forward_horizontal: u32, forward_vertical: u32) -> Vec<u8> {
    [
        P_PICTURE_HEADER.as_slice(),
        &p_coding_extension(coding, forward_horizontal, forward_vertical),
    ]
    .concat()
}

/// The I reference of the first P picture tests: a 48 by 16 picture,
/// three macroblocks wide, whose luminance differs per macroblock and
/// whose chrominance differs per plane, so a prediction that reads the
/// wrong macroblock's samples or swaps the planes is caught.
///
/// Working, per clause. 7.2.1: the predictors start each slice at 128,
/// Table 7-2, and each DC becomes its colour component's predictor.
/// Macroblock 0, block 0, size 3 '101', differential '100' = 4, at or
/// above half_range 4, DC 132. Blocks 1 to 3 size 0, 132. Cb size 2
/// '10', differential '11' = 3, at or above 2, DC 131. Cr size 2 '10',
/// differential '01' = 1, below 2, so (1 + 1) - 4 = -2, DC 126.
/// Macroblock 1, block 0, size 3 '101', differential '010' = 2, below 4,
/// so (2 + 1) - 8 = -5, DC 127. Blocks 1 to 3 size 0, 127. Cb and Cr
/// size 0, 131 and 126. Macroblock 2, block 0, size 4 '110',
/// differential '1001' = 9, at or above 8, DC 136. Blocks 1 to 3 size 0,
/// 136. Cb and Cr size 0, 131 and 126. 7.4.1 and 7.5: a DC alone block
/// of DC d reconstructs F[0][0] = 8 * d, whose IDCT is d at every
/// sample, so luminance columns 0 to 15 are 132, 16 to 31 are 127 and
/// 32 to 47 are 136, blue chrominance is 131 and red is 126.
fn reference_a() -> Result<Frame, VideoError> {
    let picture: Vec<u8> = [
        i_picture(PLAIN).as_slice(),
        &slice(
            1,
            // slice header, then three intra macroblocks: increment '1',
            // macroblock_type '1' (Table B.2, Intra), each block its
            // dct_dc_size code, its differential and End of Block '10'.
            "00001 0 \
             1 1 101 100 10 100 10 100 10 100 10 10 11 10 10 01 10 \
             1 1 101 010 10 100 10 100 10 100 10 00 10 00 10 \
             1 1 110 1001 10 100 10 100 10 100 10 00 10 00 10",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 16, true),
        &mut QuantMatrices::default(),
        None,
        None,
    )?;
    for y in 0..16 {
        for x in 0..48 {
            let expected = match x {
                0..=15 => 132,
                16..=31 => 127,
                _ => 136,
            };
            assert_eq!(
                luma(&frame, x, y),
                Some(expected),
                "reference row {y} column {x}"
            );
        }
    }
    assert!(
        plane_is(&frame.cb, 131),
        "the reference's blue chrominance is uniform 131"
    );
    assert!(
        plane_is(&frame.cr, 126),
        "the reference's red chrominance is uniform 126"
    );
    Ok(frame)
}

/// A P picture whose first macroblock is coded MC, Not Coded with the
/// zero vector and no residual, whose second macroblock is skipped, and
/// whose third is coded the same way as the first. Coded without
/// residual and skipped alike copy the forward reference, 7.6.8 with
/// 7.6.6's P frame picture row.
///
/// Bits after the slice start code: quantiser_scale_code 00001,
/// extra_bit_slice 0, then macroblock 0's macroblock_address_increment
/// '1', macroblock_type '001' (Table B.3, MC, Not Coded) and its motion
/// codes '1' '1', both 0 of Table B.10, which with f_code 1 and the
/// predictors' slice start value 0 is the zero vector. Then increment
/// '011', 2 of Table B.1, which skips macroblock 1, then macroblock 2's
/// '001' '1' '1'. 7.6.3.5 resets nothing here, because both coded
/// macroblocks carry a forward vector, and 7.6.3.4 resets the predictors
/// at the skipped macroblock, which the zero vector leaves unchanged.
#[test]
fn a_p_picture_copies_its_reference_through_coded_and_skipped_macroblocks() -> Result<(), VideoError>
{
    let reference = reference_a()?;
    let picture: Vec<u8> = [
        p_picture(PLAIN, 1, 1).as_slice(),
        &slice(1, "00001 0 1 001 1 1 011 001 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 16, true),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    for y in 0..16 {
        for x in 0..48 {
            let expected = match x {
                0..=15 => 132,
                16..=31 => 127,
                _ => 136,
            };
            assert_eq!(luma(&frame, x, y), Some(expected), "row {y} column {x}");
        }
    }
    assert!(
        plane_is(&frame.cb, 131),
        "the blue chrominance copies the reference through the zero chroma vectors"
    );
    assert!(
        plane_is(&frame.cr, 126),
        "as the red chrominance plane does"
    );
    Ok(())
}

/// The I reference of the half-sample and predictor reset tests: a 32 by
/// 16 picture whose first macroblock is uniform 100 and whose second is
/// uniform 149, with blue chrominance 60 then 200 and red chrominance
/// 120, so the half-sample tap, the chroma vector's halving and the
/// predictor carry all land on boundaries.
///
/// Working, per clause. 7.2.1, predictors from 128. Macroblock 0, block
/// 0, size 5 '1110', differential '00011' = 3, below half_range 16, so
/// (3 + 1) - 32 = -28, DC 100. Blocks 1 to 3 size 0, 100. Cb size 7
/// '1111110', differential '0111011' = 59, below 64, so (59 + 1) - 128
/// = -68, DC 60. Cr size 4 '1110', differential '0111' = 7, below 8, so
/// (7 + 1) - 16 = -8, DC 120. Macroblock 1, block 0, size 6 '11110',
/// differential '110001' = 49, at or above 32, DC 100 + 49 = 149. Blocks
/// 1 to 3 size 0, 149. Cb size 8 '11111110', differential '10001100' =
/// 140, at or above 128, DC 60 + 140 = 200. Cr size 0, 120.
fn reference_b() -> Result<Frame, VideoError> {
    let picture: Vec<u8> = [
        i_picture(PLAIN).as_slice(),
        &slice(
            1,
            "00001 0 \
             1 1 1110 00011 10 100 10 100 10 100 10 1111110 0111011 10 1110 0111 10 \
             1 1 11110 110001 10 100 10 100 10 100 10 11111110 10001100 10 00 10",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(32, 16, true),
        &mut QuantMatrices::default(),
        None,
        None,
    )?;
    for y in 0..16 {
        for x in 0..32 {
            let expected = if x < 16 { 100 } else { 149 };
            assert_eq!(
                luma(&frame, x, y),
                Some(expected),
                "reference row {y} column {x}"
            );
        }
    }
    for y in 0..8 {
        for x in 0..16 {
            let expected = if x < 8 { 60 } else { 200 };
            assert_eq!(
                frame.cb.get(y * 16 + x),
                Some(&expected),
                "reference cb row {y} column {x}"
            );
        }
    }
    assert!(
        plane_is(&frame.cr, 120),
        "the reference's red chrominance is uniform 120"
    );
    Ok(frame)
}

/// A P macroblock with a forward half-sample vector and a non-intra
/// residual in its first luminance block alone, followed by a macroblock
/// whose vector decodes to zero against the predictor the first left.
///
/// The reference is `reference_b`. Bits after the slice start code:
/// quantiser_scale_code 00001, extra_bit_slice 0, then macroblock 0:
/// increment '1', macroblock_type '00010' (Table B.3, MC+Q, Coded),
/// quantiser_scale_code '10000' = 16, horizontal motion_code '010' = +1
/// and vertical motion_code '1' = 0 of Table B.10, coded_block_pattern
/// '1010' = 32 of Table B.9, block 0 alone, whose bits are the first
/// coefficient '1' '0' (7.2.2.2's '1s' form, run 0 level +1 at position
/// 0) and End of Block '10'. Then macroblock 1: increment '1',
/// macroblock_type '001' (MC, Not Coded), horizontal motion_code '011'
/// = -1 and vertical '1'.
///
/// 7.6.3.1 with f_code 1 and the slice start predictor 0: macroblock 0's
/// vector'[0][0][1:0] = (1, 0), and PMV[0][0][1:0] = (1, 0). 7.6.4:
/// int_vec[0] = 1 DIV 2 = 0 with half_flag[0] set, so each luminance
/// prediction is (reference[y][x] + reference[y][x + 1]) / 2 with
/// half-integers away from zero: 100 over the uniform region and (100 +
/// 149) / 2 = 124.5, away from zero 125, at column 15.
///
/// 7.4.2.3 with the default non-intra weight 16, 6.3.11, and
/// quantiser_scale 32, Table 7-6's linear column for code 16:
/// F[0][0] = (2 * 1 + 1) * 16 * 32 / 32 = 48. The sum of F is even, so
/// 7.4.4 raises F[7][7] from 0 to 1, whose contribution is at most 1/4
/// and changes no rounding. 7.5: the IDCT of F[0][0] = 48 is 1/4 * 1/2 *
/// 48 = 6 at every sample of block 0.
///
/// 7.6.8: macroblock 0's rows 0 to 7, block 0's region, are 100 + 6 =
/// 106 for columns 0 to 7, while rows 8 to 15, block 2 uncoded, keep the
/// prediction alone, as do columns 8 to 14, and column 15 is 125.
/// 7.6.3.7: the chrominance vector halves to (0, 0), so the uncoded
/// chrominance blocks copy the reference, 60 and 200 and 120. A decoder
/// that kept the full vector for chrominance would read (60 + 200) / 2 =
/// 130 at chrominance column 7.
///
/// Macroblock 1: PMV[0][0][0] is 1, so motion_code -1 gives vector' =
/// 1 - 1 = 0, and its region copies the reference, 149. A decoder that
/// reset the predictor between macroblocks would decode -1, whose half
/// sample at column 16 is (100 + 149) // 2 = 125.
#[test]
fn a_p_macroblock_predicts_half_samples_and_adds_a_non_intra_residual() -> Result<(), VideoError> {
    let reference = reference_b()?;
    let picture: Vec<u8> = [
        p_picture(PLAIN, 1, 1).as_slice(),
        &slice(
            1,
            "00001 0 \
             1 00010 10000 010 1 1010 1 0 10 \
             1 001 011 1",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(32, 16, true),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    for y in 0..16 {
        for x in 0..32 {
            let expected = if y < 8 && x < 8 {
                106
            } else if x < 15 {
                100
            } else if x == 15 {
                125
            } else {
                149
            };
            assert_eq!(luma(&frame, x, y), Some(expected), "row {y} column {x}");
        }
    }
    for y in 0..8 {
        for x in 0..16 {
            let expected = if x < 8 { 60 } else { 200 };
            assert_eq!(
                frame.cb.get(y * 16 + x),
                Some(&expected),
                "cb row {y} column {x}"
            );
        }
    }
    assert!(
        plane_is(&frame.cr, 120),
        "the red chrominance copies the reference"
    );
    Ok(())
}

/// The motion vector predictors reset at the start of every slice,
/// 7.6.3.4, so the second slice's first vector decodes against 0 and not
/// against the predictor the first slice's macroblock left.
///
/// The reference is `reference_b`. Slice 1 codes macroblock 0, MC, Not
/// Coded, with horizontal motion_code '0010' = +2 of Table B.10, which
/// with the slice start predictor 0 is vector 2, and PMV[0][0][0] = 2.
/// 7.6.4: int_vec 1, whole sample, so its prediction reads
/// reference[y][x + 1]: 100 for columns 0 to 14 and reference[16] = 149
/// at column 15.
///
/// Slice 2 opens at macroblock 1 with increment '011' and codes MC, Not
/// Coded with horizontal motion_code '011' = -1. The reset predictor 0
/// gives vector' = -1, whose int_vec is -1 DIV 2 = -1 with half_flag
/// set, so the prediction is (reference[y][x - 1] + reference[y][x]) / 2:
/// (100 + 149) / 2 = 124.5, away from zero 125, at column 16, and 149
/// after it. Without the reset the vector would be 2 - 1 = 1, whose
/// prediction at column 31 reads reference[32], outside the reference.
///
/// 7.6.3.7: the chrominance vectors halve to (1, 0) and (0, 0), so blue
/// chrominance reads (reference[x] + reference[x + 1]) / 2 over the 60
/// region, which is (60 + 200) / 2 = 130 at column 7, and copies 200
/// from column 8 on, and red stays 120.
#[test]
fn the_motion_vector_predictors_reset_at_each_slice_start() -> Result<(), VideoError> {
    let reference = reference_b()?;
    let picture: Vec<u8> = [
        p_picture(PLAIN, 1, 1).as_slice(),
        &slice(1, "00001 0 1 001 0010 1"),
        &slice(1, "00001 0 011 001 011 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(32, 16, true),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    for y in 0..16 {
        for x in 0..32 {
            let expected = match x {
                0..=14 => 100,
                15 => 149,
                16 => 125,
                _ => 149,
            };
            assert_eq!(luma(&frame, x, y), Some(expected), "row {y} column {x}");
        }
    }
    for y in 0..8 {
        for x in 0..16 {
            let expected = match x {
                0..=6 => 60,
                7 => 130,
                _ => 200,
            };
            assert_eq!(
                frame.cb.get(y * 16 + x),
                Some(&expected),
                "cb row {y} column {x}"
            );
        }
    }
    assert!(
        plane_is(&frame.cr, 120),
        "the red chrominance copies the reference"
    );
    Ok(())
}

/// The predictors also reset at a skipped macroblock, 7.6.3.4's P
/// picture row, so the macroblock after the skip decodes its vector
/// against 0 and not against the predictor before the skip.
///
/// The reference is `reference_a`. Slice 1 codes macroblock 0, MC, Not
/// Coded, with horizontal motion_code '0010' = +2, vector 2 and
/// PMV[0][0][0] = 2, then increment '011' skips macroblock 1, which
/// 7.6.6 predicts with the zero vector and 7.6.3.4 resets the
/// predictors with, then codes macroblock 2, MC, Not Coded, with
/// horizontal motion_code '011' = -1. The reset gives vector' = -1,
/// whose int_vec is -1 with half_flag set, so its prediction is
/// (reference[y][x - 1] + reference[y][x]) / 2: (127 + 136) / 2 = 131.5,
/// away from zero 132, at column 32, and 136 after it. Without the reset
/// the vector would be 2 - 1 = 1, whose prediction at column 47 reads
/// reference[48], outside the reference.
///
/// Macroblock 0's vector 2 predicts reference[y][x + 1]: 132 for columns
/// 0 to 14 and reference[16] = 127 at column 15, and the skipped
/// macroblock copies columns 16 to 31, 127. The chrominance vectors
/// halve to whole or zero samples over uniform planes, so blue stays 131
/// and red 126.
#[test]
fn the_motion_vector_predictors_reset_after_a_skipped_macroblock() -> Result<(), VideoError> {
    let reference = reference_a()?;
    let picture: Vec<u8> = [
        p_picture(PLAIN, 1, 1).as_slice(),
        &slice(1, "00001 0 1 001 0010 1 011 001 011 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 16, true),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    for y in 0..16 {
        for x in 0..48 {
            let expected = match x {
                0..=14 => 132,
                15..=31 => 127,
                32 => 132,
                _ => 136,
            };
            assert_eq!(luma(&frame, x, y), Some(expected), "row {y} column {x}");
        }
    }
    assert!(
        plane_is(&frame.cb, 131),
        "the blue chrominance copies the reference"
    );
    assert!(
        plane_is(&frame.cr, 126),
        "as the red chrominance plane does"
    );
    Ok(())
}

/// The DC predictors reset whenever a non-intra macroblock is decoded,
/// 7.2.1, so an intra macroblock of a P picture after one predicts its DC
/// from Table 7-2's 128 and not from the intra macroblock before it.
///
/// The reference is `reference_a`. Bits after the slice start code:
/// quantiser_scale_code 00001, extra_bit_slice 0, then macroblock 0:
/// increment '1', macroblock_type '00011' (Table B.3, Intra), luminance
/// block 0 size 3 '101' with differential '100' = 4, at or above
/// half_range 4, so DC 128 + 4 = 132, blocks 1 to 3 size 0 '100', Cb
/// size 2 '10' with differential '11' = 3, at or above 2, so DC 131, Cr
/// size 0 '00', DC 128, every block closed by End of Block '10'.
/// Macroblock 1: increment '1', macroblock_type '001' (MC, Not Coded),
/// motion codes '1' '1', the zero vector, so it copies the reference:
/// luminance 127, Cb 131 and Cr 126. Macroblock 2: increment '1',
/// macroblock_type '00011', every block size 0, so each DC is its
/// predictor.
///
/// 7.2.1: macroblock 1 is non-intra and resets the predictors to 128, so
/// macroblock 2's DCs are all 128, and 7.4.1 with 7.5 reconstruct 128 at
/// every sample, an intra macroblock adding no prediction, 7.6. A decoder
/// that kept the predictors across the non-intra macroblock would give
/// luminance 132 and Cb 131 there, and one that added the prediction to
/// the intra macroblock would saturate it at 255.
#[test]
fn the_dc_predictors_reset_after_a_non_intra_macroblock() -> Result<(), VideoError> {
    let reference = reference_a()?;
    let picture: Vec<u8> = [
        p_picture(PLAIN, 1, 1).as_slice(),
        &slice(
            1,
            "00001 0 \
             1 00011 101 100 10 100 10 100 10 100 10 10 11 10 00 10 \
             1 001 1 1 \
             1 00011 100 10 100 10 100 10 100 10 00 10 00 10",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 16, true),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    expect_three_macroblocks(&frame, [132, 127, 128], [131, 131, 128], [128, 126, 128]);
    Ok(())
}

/// The DC predictors also reset whenever a macroblock is skipped, 7.2.1.
///
/// As `the_dc_predictors_reset_after_a_non_intra_macroblock`, except
/// that macroblock 1 is skipped by macroblock 2's increment '011', 2 of
/// Table B.1, and 7.6.6 predicts it from the reference with the zero
/// vector, luminance 127, Cb 131 and Cr 126. The reset gives macroblock
/// 2 DCs of 128, where a decoder that kept the predictors across the
/// skip would give luminance 132 and Cb 131.
#[test]
fn the_dc_predictors_reset_after_a_skipped_macroblock() -> Result<(), VideoError> {
    let reference = reference_a()?;
    let picture: Vec<u8> = [
        p_picture(PLAIN, 1, 1).as_slice(),
        &slice(
            1,
            "00001 0 \
             1 00011 101 100 10 100 10 100 10 100 10 10 11 10 00 10 \
             011 00011 100 10 100 10 100 10 100 10 00 10 00 10",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 16, true),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    expect_three_macroblocks(&frame, [132, 127, 128], [131, 131, 128], [128, 126, 128]);
    Ok(())
}

/// Asserts a 48 by 16 frame whose three macroblocks are each uniform,
/// with the luminance, Cb and Cr values given per macroblock.
fn expect_three_macroblocks(frame: &Frame, y: [u8; 3], cb: [u8; 3], cr: [u8; 3]) {
    for row in 0..16 {
        for column in 0..48 {
            assert_eq!(
                luma(frame, column, row),
                y.get(column / 16).copied(),
                "row {row} column {column}"
            );
        }
    }
    for row in 0..8 {
        for column in 0..24 {
            assert_eq!(
                frame.cb.get(row * 24 + column),
                cb.get(column / 8),
                "cb row {row} column {column}"
            );
            assert_eq!(
                frame.cr.get(row * 24 + column),
                cr.get(column / 8),
                "cr row {row} column {column}"
            );
        }
    }
}

/// A P macroblock that codes no forward vector, No MC, Coded of Table
/// B.3, predicts with the zero vector and resets the motion vector
/// predictors, 7.6.3.5 and 7.6.3.4.
///
/// The reference is `reference_a`. Bits after the slice start code:
/// quantiser_scale_code '10000' = 16, quantiser_scale 32 in Table 7-6's
/// linear column, extra_bit_slice 0. Macroblock 0: increment '1',
/// macroblock_type '001' (MC, Not Coded), horizontal motion_code '0010'
/// = +2 and vertical '1' = 0, so vector'(2, 0) and PMV[0][0][0] = 2.
/// Macroblock 1: increment '1', macroblock_type '01' (No MC, Coded),
/// coded_block_pattern '1010' = 32, block 0 alone, whose bits are the
/// first coefficient '1' '0', run 0 level +1, and End of Block '10'.
/// Macroblock 2: increment '1', macroblock_type '001', horizontal
/// motion_code '011' = -1 and vertical '1'.
///
/// Macroblock 0, 7.6.4: int_vec 1, whole sample, so it reads
/// reference[y][x + 1], 132 for columns 0 to 14 and reference[16] = 127
/// at column 15. Macroblock 1: the zero vector copies 127, and 7.4.2.3
/// with weight 16 gives F[0][0] = (2 * 1 + 1) * 16 * 32 / 32 = 48, the
/// sum even, so 7.4.4 raises F[7][7] to 1, at most 1/4 at any sample,
/// and 7.5 gives 48 / 8 = 6 over block 0, rows 0 to 7 and columns 16 to
/// 23, which become 127 + 6 = 133. Macroblock 2: the reset predictor 0
/// gives vector' -1, int_vec -1 with half_flag set, so column 32 is
/// (127 + 136) // 2 = 131.5, away from zero 132, and columns 33 to 47 are
/// 136. A decoder that skipped the reset would decode 2 - 1 = 1, whose
/// tap at column 47 reads column 48, outside the reference.
#[test]
fn a_p_macroblock_without_a_forward_vector_resets_the_predictors() -> Result<(), VideoError> {
    let reference = reference_a()?;
    let picture: Vec<u8> = [
        p_picture(PLAIN, 1, 1).as_slice(),
        &slice(
            1,
            "10000 0 \
             1 001 0010 1 \
             1 01 1010 1 0 10 \
             1 001 011 1",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 16, true),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    for y in 0..16 {
        for x in 0..48 {
            let expected = match x {
                0..=14 => 132,
                16..=23 if y < 8 => 133,
                15..=31 => 127,
                32 => 132,
                _ => 136,
            };
            assert_eq!(luma(&frame, x, y), Some(expected), "row {y} column {x}");
        }
    }
    assert!(
        plane_is(&frame.cb, 131),
        "the blue chrominance copies the reference"
    );
    assert!(
        plane_is(&frame.cr, 126),
        "as the red chrominance plane does"
    );
    Ok(())
}

/// A P macroblock of an interlaced frame, frame_pred_frame_dct 0, reads
/// frame_motion_type and dct_type, 6.2.5.1, and places a field DCT
/// residual on the top field rows, Figure 6-14, over a frame prediction.
///
/// The reference is a 16 by 32 frame, two macroblock rows of an
/// interlaced sequence, mb_height 2 * ((32 + 31) / 32) = 2 by 6.3.3,
/// uniform luminance 100, Cb 60 and Cr 120. Slice 1, macroblock 0:
/// increment '1', macroblock_type '00010' (MC, Coded, Quant),
/// frame_motion_type '10' (Frame-based, Table 6-17), dct_type '1',
/// quantiser_scale_code '10000' = 16, scale 32, motion codes '1' '1', the
/// zero vector, coded_block_pattern '1010' = 32, block 0 '1' '0' and
/// '10'. As in `a_p_macroblock_predicts_half_samples_and_adds_a_non_intra_residual`,
/// block 0's residual is 6 at every sample. Slice 2, macroblock row 1:
/// increment '1', macroblock_type '001' (MC, Not Coded),
/// frame_motion_type '10', no dct_type because the macroblock is neither
/// intra nor pattern coded, then motion codes '1' '1'.
///
/// Figure 6-14 with dct_type 1: block 0 holds the top field rows 0, 2 to
/// 14 of columns 0 to 7, which become 106, and every other sample keeps
/// the prediction, 100. A decoder that read dct_type as 0 would add 6 on
/// rows 0 to 7, one that read no frame_motion_type would misread every
/// later field, and one that read dct_type in the second macroblock would
/// take its first motion code as dct_type and run out of bits.
#[test]
fn an_interlaced_p_macroblock_reads_its_motion_type_and_dct_type() -> Result<(), VideoError> {
    let reference = Frame {
        width: 16,
        height: 32,
        y: vec![100; 512],
        cb: vec![60; 128],
        cr: vec![120; 128],
    };
    let interlaced = Coding {
        frame_pred_frame_dct: false,
        ..PLAIN
    };
    let picture: Vec<u8> = [
        p_picture(interlaced, 1, 1).as_slice(),
        &slice(1, "00001 0 1 00010 10 1 10000 1 1 1010 1 0 10"),
        &slice(2, "00001 0 1 001 10 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 32, false),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    for y in 0..32 {
        for x in 0..16 {
            let expected = if y < 16 && y % 2 == 0 && x < 8 {
                106
            } else {
                100
            };
            assert_eq!(luma(&frame, x, y), Some(expected), "row {y} column {x}");
        }
    }
    assert!(
        plane_is(&frame.cb, 60),
        "the blue chrominance copies the reference"
    );
    assert!(
        plane_is(&frame.cr, 120),
        "as the red chrominance plane does"
    );
    Ok(())
}

/// An intra macroblock of a P picture without concealment motion vectors
/// resets the motion vector predictors, 7.6.3.4, so the next macroblock's
/// vector decodes against 0.
///
/// The reference is `reference_a`. Bits after the slice start code:
/// quantiser_scale_code 00001, extra_bit_slice 0. Macroblock 0:
/// increment '1', macroblock_type '001' (MC, Not Coded), horizontal
/// motion_code '0010' = +2 and vertical '1', so vector'(2, 0) and
/// PMV[0][0][0] = 2. Macroblock 1: increment '1', macroblock_type
/// '00011' (Intra), every block size 0 and End of Block '10', so with
/// the DC predictors at 128, reset by macroblock 0 under 7.2.1, every
/// sample is 128. Macroblock 2: increment '1', macroblock_type '001',
/// horizontal motion_code '011' = -1 and vertical '1'.
///
/// Macroblock 0, 7.6.4: int_vec 1, so it reads reference[y][x + 1], 132
/// for columns 0 to 14 and reference[16] = 127 at column 15, and its
/// chrominance vector halves to (1, 0), a half sample over the uniform
/// planes, 131 and 126. Macroblock 2: the reset predictor gives vector'
/// -1, int_vec -1 with half_flag set, so column 32 is (127 + 136) // 2 =
/// 131.5, away from zero 132, and columns 33 to 47 are 136, and its
/// chrominance vector -1 / 2 truncates to 0 and copies 131 and 126.
/// Without the reset the vector would be 2 - 1 = 1, whose tap at column
/// 47 reads column 48, outside the reference.
#[test]
fn an_intra_macroblock_of_a_p_picture_resets_the_motion_vector_predictors() -> Result<(), VideoError>
{
    let reference = reference_a()?;
    let picture: Vec<u8> = [
        p_picture(PLAIN, 1, 1).as_slice(),
        &slice(
            1,
            "00001 0 \
             1 001 0010 1 \
             1 00011 100 10 100 10 100 10 100 10 00 10 00 10 \
             1 001 011 1",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 16, true),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    for y in 0..16 {
        for x in 0..48 {
            let expected = match x {
                0..=14 => 132,
                15 => 127,
                16..=31 => 128,
                32 => 132,
                _ => 136,
            };
            assert_eq!(luma(&frame, x, y), Some(expected), "row {y} column {x}");
        }
    }
    for y in 0..8 {
        for x in 0..24 {
            let (cb, cr) = if (8..16).contains(&x) {
                (128, 128)
            } else {
                (131, 126)
            };
            assert_eq!(frame.cb.get(y * 24 + x), Some(&cb), "cb row {y} column {x}");
            assert_eq!(frame.cr.get(y * 24 + x), Some(&cr), "cr row {y} column {x}");
        }
    }
    Ok(())
}

/// The reference of the two row P tests: a 48 by 32 progressive frame,
/// three macroblocks wide and two high, whose samples differ per
/// macroblock row and per macroblock column. Luminance is 40 on rows 0
/// to 15 and 140 on rows 16 to 31, plus 20 per 16 column band. Blue
/// chrominance is 70 on rows 0 to 7 and 90 on rows 8 to 15, red 200 and
/// 230, each plus 10 per 8 column band. A prediction or a placement that
/// lands on the wrong macroblock row, or the wrong column, reads another
/// value.
fn two_row_reference() -> Frame {
    let y = (0..32usize)
        .flat_map(|row| {
            (0..48usize).map(move |column| {
                let base = if row < 16 { 40 } else { 140 };
                base + 20 * u8::try_from(column / 16).unwrap_or(0)
            })
        })
        .collect();
    let chroma = |top: u8, bottom: u8| -> Vec<u8> {
        (0..16usize)
            .flat_map(|row| {
                (0..24usize).map(move |column| {
                    let base = if row < 8 { top } else { bottom };
                    base + 10 * u8::try_from(column / 8).unwrap_or(0)
                })
            })
            .collect()
    };
    Frame {
        width: 48,
        height: 32,
        y,
        cb: chroma(70, 90),
        cr: chroma(200, 230),
    }
}

/// The reference's luminance at column `x` and row `y`, the rule of
/// `two_row_reference`.
fn two_row_luma(x: usize, y: usize) -> u8 {
    let base = if y < 16 { 40 } else { 140 };
    base + 20 * u8::try_from(x / 16).unwrap_or(0)
}

/// The reference's chrominance at column `x` and row `y` with the band
/// bases `top` and `bottom`, the rule of `two_row_reference`.
fn two_row_chroma(top: u8, bottom: u8, x: usize, y: usize) -> u8 {
    let base = if y < 8 { top } else { bottom };
    base + 10 * u8::try_from(x / 8).unwrap_or(0)
}

/// A two row P picture, each row holding a skipped macroblock, whose
/// second row also codes an MC, Coded macroblock with a luminance and a
/// red chrominance residual, the red one driven past 255.
///
/// The reference is `two_row_reference`. Slice 1, macroblock row 0:
/// quantiser_scale_code 00001, extra_bit_slice 0, then macroblock 0,
/// increment '1', macroblock_type '001' (MC, Not Coded), motion codes
/// '1' '1', the zero vector, increment '011' skipping macroblock 1, and
/// macroblock 2 as macroblock 0. Slice 2, macroblock row 1:
/// quantiser_scale_code '11111' = 31, quantiser_scale 62 in Table 7-6's
/// linear column, extra_bit_slice 0, then macroblock 0: increment '1',
/// macroblock_type '1' (MC, Coded), motion codes '1' '1',
/// coded_block_pattern '0010100' = 33 of Table B.9, blocks 0 and 5,
/// block 0 the first coefficient '1' '0', run 0 level +1, and End of
/// Block '10', block 5 '00101' '0', run 0 level +3 of Table B.14, and
/// '10'. Then increment '011' skips macroblock 1 and macroblock 2 is
/// MC, Not Coded with the zero vector.
///
/// Every vector is zero, 7.6.3.5 and 7.6.6, so every prediction is the
/// reference at the macroblock's own position. 7.4.2.3 with weight 16
/// and scale 62: block 0's F[0][0] = (2 * 1 + 1) * 16 * 62 / 32 = 2976 /
/// 32 = 93, block 5's (2 * 3 + 1) * 16 * 62 / 32 = 6944 / 32 = 217. Both
/// sums are odd, so 7.4.4 changes nothing, and 7.5 gives 93 / 8 = 11.625,
/// nearest 12, and 217 / 8 = 27.125, nearest 27, at every sample. 7.6.8:
/// luminance rows 16 to 23, columns 0 to 7, are 140 + 12 = 152, and red
/// chrominance rows 8 to 15, columns 0 to 7, are 230 + 27 = 257,
/// saturated to 255. Every other sample copies the reference. A decoder
/// that placed or predicted row 1 at row 0 would leave row 1's skipped
/// macroblock at zero or read 40 and 70 there, and one that wrapped the
/// sum would write 1.
#[test]
fn a_two_row_p_picture_predicts_each_row_from_its_own_row() -> Result<(), VideoError> {
    let reference = two_row_reference();
    let picture: Vec<u8> = [
        p_picture(PLAIN, 1, 1).as_slice(),
        &slice(1, "00001 0 1 001 1 1 011 001 1 1"),
        &slice(2, "11111 0 1 1 1 1 0010100 1 0 10 00101 0 10 011 001 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 32, true),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    for y in 0..32 {
        for x in 0..48 {
            let expected = if (16..24).contains(&y) && x < 8 {
                152
            } else {
                two_row_luma(x, y)
            };
            assert_eq!(luma(&frame, x, y), Some(expected), "row {y} column {x}");
        }
    }
    for y in 0..16 {
        for x in 0..24 {
            let cr = if y >= 8 && x < 8 {
                255
            } else {
                two_row_chroma(200, 230, x, y)
            };
            assert_eq!(
                frame.cb.get(y * 24 + x),
                Some(&two_row_chroma(70, 90, x, y)),
                "cb row {y} column {x}"
            );
            assert_eq!(frame.cr.get(y * 24 + x), Some(&cr), "cr row {y} column {x}");
        }
    }
    Ok(())
}

/// Motion vectors with f_code 2 horizontally and 3 vertically, whose
/// motion codes carry motion_residual bits, decode by 7.6.3.1 and
/// predict across the reference's macroblock row boundary with a
/// vertical half sample.
///
/// The reference is `two_row_reference`. Slice 1 copies macroblock row 0
/// as in `a_two_row_p_picture_predicts_each_row_from_its_own_row`, motion
/// code '1' = 0 reading no residual, 6.2.5.2.1. Slice 2, quantiser_scale_code
/// 00001, extra_bit_slice 0: macroblock 0, '1' '001' '1' '1', the zero
/// vector. Macroblock 1: '1' '001', then horizontal motion_code '0010' =
/// +2 with r_size = 2 - 1 = 1 residual bit '1', and vertical
/// motion_code '011' = -1 with r_size = 3 - 1 = 2 residual bits '10' =
/// 2. Macroblock 2: '1' '001', horizontal '0011' = -2 with residual '1',
/// vertical '010' = +1 with residual '10'.
///
/// 7.6.3.1, macroblock 1, horizontal: f = 2, delta = ((2 - 1) * 2) + 1 +
/// 1 = 4, and the predictor 0 gives vector' 4 inside [-32 : 31].
/// Vertical: f = 4, delta = ((1 - 1) * 4) + 2 + 1 = 3, negated to -3,
/// vector' -3 inside [-64 : 63]. Macroblock 2: horizontal delta -4 on
/// PMV 4 and vertical delta +3 on PMV -3, the zero vector, so it copies
/// the reference.
///
/// 7.6.4, macroblock 1 at columns 16 to 31 and rows 16 to 31: int_vec is
/// (4 DIV 2, -3 DIV 2) = (2, -2), with half_flag set vertically alone,
/// so p[y][x] = (ref[y - 2][x + 2] + ref[y - 1][x + 2]) // 2. Columns 16
/// to 29 read the band of columns 18 to 31, plus 20, and columns 30 and
/// 31 the band of 32 and 33, plus 40. Row 16 averages rows 14 and 15,
/// 40 + band, row 17 rows 15 and 16, (40 + 140) / 2 + band = 90 + band,
/// and rows 18 to 31 140 + band: 60, 110, 160 for columns 16 to 29 and
/// 80, 130, 180 for 30 and 31.
///
/// 7.6.3.7: the chrominance vector is (4 / 2, -3 / 2) = (2, -1), the
/// division truncating, so int_vec (1, -1) with half_flag set vertically,
/// p[y][x] = (ref[y - 1][x + 1] + ref[y][x + 1]) // 2 at chroma columns
/// 8 to 15 and rows 8 to 15. Columns 8 to 14 read band 1, plus 10, and
/// column 15 band 2, plus 20. Row 8 averages rows 7 and 8: blue (70 +
/// 90) / 2 = 80 and red (200 + 230) / 2 = 215, plus band. Rows 9 to 15
/// read row 8 on: blue 90 and red 230, plus band.
#[test]
fn p_vectors_with_residuals_predict_a_vertical_half_sample() -> Result<(), VideoError> {
    let reference = two_row_reference();
    let picture: Vec<u8> = [
        p_picture(PLAIN, 2, 3).as_slice(),
        &slice(1, "00001 0 1 001 1 1 011 001 1 1"),
        &slice(
            2,
            "00001 0 1 001 1 1 1 001 0010 1 011 10 1 001 0011 1 010 10",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 32, true),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    for y in 0..32 {
        for x in 0..48 {
            let expected = if y >= 16 && (16..32).contains(&x) {
                let band = if x < 30 { 20 } else { 40 };
                match y {
                    16 => 40 + band,
                    17 => 90 + band,
                    _ => 140 + band,
                }
            } else {
                two_row_luma(x, y)
            };
            assert_eq!(luma(&frame, x, y), Some(expected), "row {y} column {x}");
        }
    }
    for y in 0..16 {
        for x in 0..24 {
            let (cb, cr) = if y >= 8 && (8..16).contains(&x) {
                let band = if x < 15 { 10 } else { 20 };
                if y == 8 {
                    (80 + band, 215 + band)
                } else {
                    (90 + band, 230 + band)
                }
            } else {
                (two_row_chroma(70, 90, x, y), two_row_chroma(200, 230, x, y))
            };
            assert_eq!(frame.cb.get(y * 24 + x), Some(&cb), "cb row {y} column {x}");
            assert_eq!(frame.cr.get(y * 24 + x), Some(&cr), "cr row {y} column {x}");
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Slice 4b2: B frame pictures, field-based prediction in frame pictures and
// dual prime in P frame pictures.
// ---------------------------------------------------------------------------

/// picture_start_code and a B picture header, 6.2.3: temporal_reference
/// 0, picture_coding_type 011, vbv_delay 0, full_pel_forward_vector 0,
/// forward_f_code 111, full_pel_backward_vector 0 and backward_f_code
/// 111 as 6.3.10 requires, extra_bit_picture 0 and two zero bits to the
/// byte boundary: 00000000 00011000 00000000 00000011 10111000.
const B_PICTURE_HEADER: [u8; 9] = [0x00, 0x00, 0x01, 0x00, 0x00, 0x18, 0x00, 0x03, 0xB8];

/// The picture coding extension of a frame picture, 6.2.3.1, as
/// `coding_extension` with every f_code given: f_code[0][0], f_code[0][1],
/// f_code[1][0] and f_code[1][1] in bit order, then top_field_first 1.
fn coding_extension_with(coding: Coding, f_code: [[u32; 2]; 2]) -> Vec<u8> {
    let bit = |flag: bool| if flag { "1" } else { "0" };
    let fpfd = bit(coding.frame_pred_frame_dct);
    let [[f00, f01], [f10, f11]] = f_code;
    let fields = format!(
        "1000 {f00:04b} {f01:04b} {f10:04b} {f11:04b} {:02b} 11 1 {fpfd} 0 {} {} {} 0 {fpfd} {fpfd} 0",
        coding.intra_dc_precision,
        bit(coding.q_scale_type),
        bit(coding.intra_vlc_format),
        bit(coding.alternate_scan),
    );
    [EXTENSION.as_slice(), &packed(&fields)].concat()
}

/// A B picture's header and coding extension, every f_code 1.
fn b_picture(coding: Coding) -> Vec<u8> {
    [
        B_PICTURE_HEADER.as_slice(),
        &coding_extension_with(coding, [[1, 1], [1, 1]]),
    ]
    .concat()
}

/// The coding of an interlaced frame picture, frame_pred_frame_dct 0, so
/// frame_motion_type is coded, 6.2.5.1, and progressive_frame 0.
const INTERLACED: Coding = Coding {
    frame_pred_frame_dct: false,
    ..PLAIN
};

/// A 16 row reference `mbs` macroblocks wide whose samples step by band:
/// luminance column x is `luma.0 + luma.1 * (x / 16)`, blue chrominance
/// column x is `cb.0 + cb.1 * (x / 8)` and red `cr.0 + cr.1 * (x / 8)`,
/// every row alike. A prediction from the wrong reference, the wrong
/// vector or the wrong rounding reads another value.
fn band_reference(mbs: usize, luma: (u8, u8), cb: (u8, u8), cr: (u8, u8)) -> Frame {
    let width = 16 * mbs;
    // The chrominance planes are width / 2 by 8, banded every 8 columns.
    let band = |(base, step): (u8, u8)| -> Vec<u8> {
        (0..width / 2 * 8)
            .map(|index| base + step * u8::try_from((index % (width / 2)) / 8).unwrap_or(0))
            .collect()
    };
    let y = (0..width * 16)
        .map(|index| luma.0 + luma.1 * u8::try_from((index % width) / 16).unwrap_or(0))
        .collect();
    Frame {
        width,
        height: 16,
        y,
        cb: band(cb),
        cr: band(cr),
    }
}

/// The forward reference of the B tests: luminance 100, 120, 140, 160 and
/// 180 per macroblock band, blue chrominance 60, 70, 80, 90 and 100 per 8
/// column band, red chrominance uniform 120.
fn forward_bands(mbs: usize) -> Frame {
    band_reference(mbs, (100, 20), (60, 10), (120, 0))
}

/// The backward reference of the B tests: luminance 51, 61, 71, 81 and
/// 91 per macroblock band, blue chrominance uniform 31, red uniform 201.
/// Every forward and backward luminance pair sums odd within a band, so
/// the `//` of 7.6.7 has a half to round there.
fn backward_bands(mbs: usize) -> Frame {
    band_reference(mbs, (51, 10), (31, 0), (201, 0))
}

/// Asserts every sample of `frame` against the hand-computed rules
/// `luma(x, y)`, `cb(x, y)` and `cr(x, y)`.
fn expect_frame(
    frame: &Frame,
    luma_rule: impl Fn(usize, usize) -> u8,
    cb_rule: impl Fn(usize, usize) -> u8,
    cr_rule: impl Fn(usize, usize) -> u8,
) {
    for y in 0..frame.height {
        for x in 0..frame.width {
            assert_eq!(
                luma(frame, x, y),
                Some(luma_rule(x, y)),
                "luma row {y} column {x}"
            );
        }
    }
    let chroma_width = frame.width / 2;
    for y in 0..frame.height / 2 {
        for x in 0..chroma_width {
            assert_eq!(
                frame.cb.get(y * chroma_width + x),
                Some(&cb_rule(x, y)),
                "cb row {y} column {x}"
            );
            assert_eq!(
                frame.cr.get(y * chroma_width + x),
                Some(&cr_rule(x, y)),
                "cr row {y} column {x}"
            );
        }
    }
}

/// A B picture whose two macroblocks are Interp, Not Coded, Table B.4's
/// '10', so each predicts forward and backward from two distinct
/// references and averages them with 7.6.7.1's `(forward + backward) // 2`.
///
/// The references are `forward_bands(2)` and `backward_bands(2)`. Bits
/// after the slice start code: quantiser_scale_code 00001,
/// extra_bit_slice 0. Macroblock 0: increment '1', macroblock_type '10',
/// no frame_motion_type under frame_pred_frame_dct 1, then
/// motion_vectors(0), horizontal motion_code '0010' = +2 and vertical
/// '1' = 0, and motion_vectors(1), '1' and '1'. Macroblock 1: increment
/// '1', '10', forward horizontal '0011' = -2 and vertical '1', backward
/// horizontal '011' = -1 and vertical '1'.
///
/// 7.6.3.1 with f_code 1 and the slice start predictors 0: macroblock 0's
/// forward vector is (2, 0) and its backward (0, 0). Macroblock 1's
/// forward is 2 - 2 = 0 against PMV[0][0] and its backward 0 - 1 = -1
/// against PMV[0][1], each direction keeping its own predictor.
///
/// Luminance, 7.6.4 then 7.6.7.1. Macroblock 0, forward F[x + 1]: 100
/// for columns 0 to 14 and 120 at column 15, backward B[x] = 51. The
/// average is (100 + 51) // 2 = 75.5, away from zero 76, and at column
/// 15 (120 + 51) // 2 = 85.5, 86. Macroblock 1, forward F[x] = 120,
/// backward the half sample (B[x - 1] + B[x]) // 2: at column 16 (51 +
/// 61) // 2 = 56, then 61. The averages are (120 + 56) // 2 = 88 at
/// column 16 and (120 + 61) // 2 = 90.5, 91, after it.
///
/// Chrominance, 7.6.3.7's 4:2:0 halving with truncation: macroblock 0's
/// forward (1, 0), a half sample, and backward (0, 0), macroblock 1's
/// forward (0, 0) and backward -1 / 2 = 0. Blue, macroblock 0: forward 60
/// for columns 0 to 6 and (60 + 70) // 2 = 65 at column 7, backward 31,
/// averages (60 + 31) // 2 = 45.5, 46, and (65 + 31) // 2 = 48.
/// Macroblock 1: (70 + 31) // 2 = 50.5, 51. Red: (120 + 201) // 2 =
/// 160.5, 161, everywhere. Truncating the average would give 75, 85, 90,
/// 45, 50 and 160, and swapping the references would give 81 at column
/// 15.
#[test]
fn a_b_macroblock_averages_its_forward_and_backward_predictions() -> Result<(), VideoError> {
    let forward = forward_bands(2);
    let backward = backward_bands(2);
    let picture: Vec<u8> = [
        b_picture(PLAIN).as_slice(),
        &slice(1, "00001 0 1 10 0010 1 1 1 1 10 0011 1 011 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(32, 16, true),
        &mut QuantMatrices::default(),
        Some(&forward),
        Some(&backward),
    )?;
    expect_frame(
        &frame,
        |x, _| match x {
            0..=14 => 76,
            15 => 86,
            16 => 88,
            _ => 91,
        },
        |x, _| match x {
            0..=6 => 46,
            7 => 48,
            _ => 51,
        },
        |_, _| 161,
    );
    Ok(())
}

/// A backward-only B macroblock, Bwd, Not Coded of Table B.4, '010',
/// reads the backward reference alone, and needs no forward reference,
/// as at the start of a closed group of pictures.
///
/// The backward reference is `backward_bands(2)`. Macroblock 0:
/// increment '1', macroblock_type '010', motion_vectors(1) with
/// horizontal '0010' = +2 and vertical '1', vector (2, 0) and
/// PMV[0][1] = (2, 0). Macroblock 1: '1' '010', horizontal '0011' = -2,
/// 2 - 2 = 0, vertical '1'.
///
/// 7.6.4: macroblock 0 reads B[x + 1], 51 for columns 0 to 14 and 61 at
/// column 15, and macroblock 1 copies 61. 7.6.3.7: the chrominance
/// vectors are (1, 0) and (0, 0) over the uniform backward planes, 31
/// and 201. A decoder that read the forward reference would give 100 or
/// more, and one that needed a forward reference would refuse the
/// picture. With a forward reference present the samples are the same.
#[test]
fn a_backward_only_b_macroblock_reads_the_backward_reference() -> Result<(), VideoError> {
    let forward = forward_bands(2);
    let backward = backward_bands(2);
    let picture: Vec<u8> = [
        b_picture(PLAIN).as_slice(),
        &slice(1, "00001 0 1 010 0010 1 1 010 0011 1"),
        &SEQUENCE_END,
    ]
    .concat();
    for forward in [None, Some(&forward)] {
        let frame = decode_picture(
            &picture,
            &sequence(32, 16, true),
            &mut QuantMatrices::default(),
            forward,
            Some(&backward),
        )?;
        expect_frame(
            &frame,
            |x, _| if x < 15 { 51 } else { 61 },
            |_, _| 31,
            |_, _| 201,
        );
    }
    Ok(())
}

/// A skipped B macroblock keeps the previous macroblock's directions and
/// takes its vectors from the predictors, which the skip leaves alone,
/// 7.6.6.4.
///
/// The references are `forward_bands(3)` and `backward_bands(3)`.
/// Macroblock 0: increment '1', Interp, Not Coded '10', forward
/// horizontal '0010' = +2 and vertical '1', backward horizontal '010' =
/// +1 and vertical '1': forward (2, 0) and backward (1, 0), which become
/// PMV[0][0] and PMV[0][1]. Increment '011', 2 of Table B.1, skips
/// macroblock 1. Macroblock 2: '10', forward horizontal '0011' = -2 and
/// vertical '1', backward horizontal '011' = -1 and vertical '1'.
///
/// Macroblock 0, luminance: forward F[x + 1], 100 then 120 at column 15,
/// backward the half sample (B[x] + B[x + 1]) // 2, 51 then (51 + 61) //
/// 2 = 56 at column 15. Averages (100 + 51) // 2 = 75.5, 76, and (120 +
/// 56) // 2 = 88.
///
/// Macroblock 1, skipped: both directions as macroblock 0, Frame-based,
/// forward vector PMV[0][0] = (2, 0) and backward PMV[0][1] = (1, 0).
/// Forward 120 for columns 16 to 30 and 140 at 31, backward 61 and (61 +
/// 71) // 2 = 66 at 31. Averages (120 + 61) // 2 = 90.5, 91, and (140 +
/// 66) // 2 = 103. Zeroed vectors would give 91 at column 31.
///
/// Macroblock 2: the predictors survived the skip, so forward is 2 - 2 =
/// 0 and backward 1 - 1 = 0: (140 + 71) // 2 = 105.5, 106. Predictors
/// reset at the skip, as a P picture's are, would give forward -2 and
/// backward -1, and at column 32 (120 + 66) // 2 = 93.
///
/// Blue chrominance, vectors halved with truncation: forward (1, 0) and
/// backward (0, 0) for macroblocks 0 and 1, both (0, 0) for macroblock
/// 2, backward 31 throughout. Macroblock 0: forward 60, 65 at column 7,
/// averages 46 and (65 + 31) // 2 = 48. Macroblock 1: forward 70, (70 +
/// 80) // 2 = 75 at column 15, averages (70 + 31) // 2 = 50.5, 51, and
/// (75 + 31) // 2 = 53. Macroblock 2: (80 + 31) // 2 = 55.5, 56. Red:
/// 161 everywhere.
#[test]
fn a_skipped_b_macroblock_keeps_the_previous_prediction() -> Result<(), VideoError> {
    let forward = forward_bands(3);
    let backward = backward_bands(3);
    let picture: Vec<u8> = [
        b_picture(PLAIN).as_slice(),
        &slice(1, "00001 0 1 10 0010 1 010 1 011 10 0011 1 011 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 16, true),
        &mut QuantMatrices::default(),
        Some(&forward),
        Some(&backward),
    )?;
    expect_frame(
        &frame,
        |x, _| match x {
            0..=14 => 76,
            15 => 88,
            16..=30 => 91,
            31 => 103,
            _ => 106,
        },
        |x, _| match x {
            0..=6 => 46,
            7 => 48,
            8..=14 => 51,
            15 => 53,
            _ => 56,
        },
        |_, _| 161,
    );
    Ok(())
}

/// The B picture predictor resets, 7.6.3.4: at the start of each slice
/// and at an intra macroblock without concealment vectors, and at
/// nothing else. A P picture's reset at a macroblock with no forward
/// vector does not apply, so a backward-only macroblock keeps the
/// forward predictor.
///
/// The first picture is 80 by 16 with `forward_bands(5)` and
/// `backward_bands(5)`. Macroblock 0: increment '1', Fwd, Not Coded
/// '0010', forward horizontal '0010' = +2 and vertical '1', PMV[0][0] =
/// (2, 0). Macroblock 1: '1', Bwd, Not Coded '010', backward horizontal
/// '0010' = +2 and vertical '1', PMV[0][1] = (2, 0). Macroblock 2: '1',
/// Interp '10', every motion_code '1' = 0, so forward and backward are
/// (2, 0). Macroblock 3: '1', Intra '00011', each block its DC size 0
/// and End of Block '10'. Macroblock 4: '1', Interp '10', forward and
/// backward horizontal '0011' = -2 and vertical '1'.
///
/// Luminance. Macroblock 0, F[x + 1]: 100, then 120 at column 15.
/// Macroblock 1, B[x + 1]: 61, then 71 at column 31. Macroblock 2,
/// forward F[x + 1] 140 and backward B[x + 1] 71, (140 + 71) // 2 =
/// 105.5, 106, and at column 47 (160 + 81) // 2 = 120.5, 121. A forward
/// predictor reset at macroblock 1 would give forward 140 there and 111.
/// Macroblock 3: 7.2.1 reset the DC predictors at macroblock 2, so every
/// DC is 128, and 7.4.1 with 7.5 give 128. Macroblock 4: the intra reset
/// makes both vectors -2, so F[x - 1] and B[x - 1]: at column 64 (160 +
/// 81) // 2 = 121, then (180 + 91) // 2 = 135.5, 136. Without the reset
/// both vectors would be 0, 136 at column 64.
///
/// Chrominance, vectors halved: (1, 0) for macroblocks 0 to 2 and (-1, 0)
/// for macroblock 4, whose int_vec is -1 DIV 2 = -1 with half_flag set.
/// Blue: macroblock 0 forward alone, 60, then (60 + 70) // 2 = 65 at
/// column 7. Macroblock 1 backward alone, 31. Macroblock 2, forward 80,
/// 85 at column 23, with backward 31: (80 + 31) // 2 = 55.5, 56, and
/// (85 + 31) // 2 = 58. Macroblock 3, 128. Macroblock 4, forward (90 +
/// 100) // 2 = 95 at column 32 then 100, averages (95 + 31) // 2 = 63
/// and (100 + 31) // 2 = 65.5, 66. Red: 120, 201, 161, 128 and 161.
///
/// The second picture is 32 by 16 with two slices in one row, 6.1.2.
/// Slice 1 codes macroblock 0, Interp with forward and backward
/// horizontal '0010' = +2. Slice 2 opens at macroblock 1 with increment
/// '011' and codes Interp with forward and backward horizontal '0011' =
/// -2, which the slice start reset makes -2. Macroblock 0: F[x + 1] and
/// B[x + 1], (100 + 51) // 2 = 76, at column 15 (120 + 61) // 2 = 90.5,
/// 91. Macroblock 1: F[x - 1] and B[x - 1], 76 at column 16, then 91.
/// Without the reset both vectors would be 0 and column 16 would be 91.
/// Blue: macroblock 0 forward (1, 0), 60 then 65 at column 7, with 31:
/// 46 and 48. Macroblock 1 forward (-1, 0), (60 + 70) // 2 = 65 at
/// column 8 then 70: 48, then (70 + 31) // 2 = 50.5, 51. Red 161.
#[test]
fn b_predictors_reset_at_slice_starts_and_intra_macroblocks_only() -> Result<(), VideoError> {
    let forward = forward_bands(5);
    let backward = backward_bands(5);
    let picture: Vec<u8> = [
        b_picture(PLAIN).as_slice(),
        &slice(
            1,
            "00001 0 \
             1 0010 0010 1 \
             1 010 0010 1 \
             1 10 1 1 1 1 \
             1 00011 100 10 100 10 100 10 100 10 00 10 00 10 \
             1 10 0011 1 0011 1",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(80, 16, true),
        &mut QuantMatrices::default(),
        Some(&forward),
        Some(&backward),
    )?;
    expect_frame(
        &frame,
        |x, _| match x {
            0..=14 => 100,
            15 => 120,
            16..=30 => 61,
            31 => 71,
            32..=46 => 106,
            47 => 121,
            48..=63 => 128,
            64 => 121,
            _ => 136,
        },
        |x, _| match x {
            0..=6 => 60,
            7 => 65,
            8..=15 => 31,
            16..=22 => 56,
            23 => 58,
            24..=31 => 128,
            32 => 63,
            _ => 66,
        },
        |x, _| match x {
            0..=7 => 120,
            8..=15 => 201,
            24..=31 => 128,
            _ => 161,
        },
    );

    let forward = forward_bands(2);
    let backward = backward_bands(2);
    let picture: Vec<u8> = [
        b_picture(PLAIN).as_slice(),
        &slice(1, "00001 0 1 10 0010 1 0010 1"),
        &slice(1, "00001 0 011 10 0011 1 0011 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(32, 16, true),
        &mut QuantMatrices::default(),
        Some(&forward),
        Some(&backward),
    )?;
    expect_frame(
        &frame,
        |x, _| match x {
            0..=14 => 76,
            15 => 91,
            16 => 76,
            _ => 91,
        },
        |x, _| match x {
            0..=6 => 46,
            7 | 8 => 48,
            _ => 51,
        },
        |_, _| 161,
    );
    Ok(())
}

/// A `width` by 32 interlaced reference, column uniform, built from the
/// rules `luma(y)`, `cb(y)` and `cr(y)` of its frame row y.
fn interlaced_reference(
    width: usize,
    luma_rule: impl Fn(usize) -> u8,
    cb_rule: impl Fn(usize) -> u8,
    cr_rule: impl Fn(usize) -> u8,
) -> Frame {
    let chroma_width = width / 2;
    Frame {
        width,
        height: 32,
        y: (0..width * 32)
            .map(|index| luma_rule(index / width))
            .collect(),
        cb: (0..chroma_width * 16)
            .map(|index| cb_rule(index / chroma_width))
            .collect(),
        cr: (0..chroma_width * 16)
            .map(|index| cr_rule(index / chroma_width))
            .collect(),
    }
}

/// The field reference of the field-based tests, whose two fields differ.
/// Luminance top field row j, frame row 2j, is 10 + 4j, and bottom field
/// row j, frame row 2j + 1, is 151 + 2j. Blue chrominance top field row
/// j is 40 + 6j and bottom 200 - 4j, red top 90 + 2j and bottom 30 + 8j.
fn field_reference() -> Frame {
    let rule = |top: fn(u8) -> u8, bottom: fn(u8) -> u8| {
        move |row: usize| {
            let j = u8::try_from(row / 2).unwrap_or(0);
            if row.is_multiple_of(2) {
                top(j)
            } else {
                bottom(j)
            }
        }
    };
    interlaced_reference(
        16,
        rule(|j| 10 + 4 * j, |j| 151 + 2 * j),
        rule(|j| 40 + 6 * j, |j| 200 - 4 * j),
        rule(|j| 90 + 2 * j, |j| 30 + 8 * j),
    )
}

/// The value of rule `even(j)` or `odd(j)` for frame row `row` counted
/// from `first`, j being the field row within the macroblock's field.
fn by_field(row: usize, first: usize, even: impl Fn(u8) -> u8, odd: impl Fn(u8) -> u8) -> u8 {
    let local = row.saturating_sub(first);
    let j = u8::try_from(local / 2).unwrap_or(0);
    if local.is_multiple_of(2) {
        even(j)
    } else {
        odd(j)
    }
}

/// Field-based prediction in a P frame picture, Table 7-14's Field-based
/// row, with motion_vertical_field_select choosing the bottom reference
/// field for the top field's prediction.
///
/// The sequence is interlaced, 16 by 32, mb_height 2 by 6.3.3, and the
/// reference is `field_reference`. Slice 1, macroblock row 0: increment
/// '1', MC, Not Coded '001', frame_motion_type '01' (Field-based, Table
/// 6-17, motion_vector_count 2, mv_format Field), no dct_type, then
/// motion_vertical_field_select[0][0] '1' (bottom), horizontal '1' = 0,
/// vertical '0010' = +2, motion_vertical_field_select[1][0] '0' (top),
/// horizontal '1', vertical '010' = +1. Slice 2, row 1: '1' '001' '01',
/// select '0', '1', '1', then select '1', '1', vertical '0011' = -2.
///
/// 7.6.3.1, field-in-frame: each predictor starts the slice at 0, and
/// 0 DIV 2 = 0, so row 0's top vector is (0, 2) and bottom (0, 1), and
/// row 1's top (0, 0) and bottom (0, -2), all in field rows.
///
/// Luminance, 7.6.4 on the selected field from field row 8 mb_y, each
/// field's rows placed on the macroblock's rows of that parity. Row 0,
/// top field rows j = 0 to 7, frame rows 2j, from the bottom reference
/// field one field row down: 151 + 2(j + 1) = 153 + 2j. Bottom field
/// rows, frame rows 2j + 1, from the top reference field half a field
/// row down: (10 + 4j + 14 + 4j) // 2 = 12 + 4j. Row 1, top from the top
/// field at field row 8 + j: 42 + 4j. Bottom from the bottom field one
/// field row up, int_vec -1: 151 + 2(7 + j) = 165 + 2j.
///
/// Chrominance, 7.6.3.7: row 0's vectors scale to (0, 1) and (0, 0), row
/// 1's to (0, 0) and (0, -1), 8 by 4 per field from chroma field row 4
/// mb_y, 7.6.7.2. Row 0 top, from the bottom field with a half row:
/// blue (200 - 4j + 196 - 4j) // 2 = 198 - 4j, red (30 + 8j + 38 + 8j)
/// // 2 = 34 + 8j. Row 0 bottom, from the top field: blue 40 + 6j, red
/// 90 + 2j. Row 1 top, the top field at 4 + j: blue 64 + 6j, red 98 +
/// 2j. Row 1 bottom, the bottom field with int_vec -1 and a half row:
/// blue (200 - 4(3 + j) + 200 - 4(4 + j)) // 2 = 186 - 4j, red (54 + 8j +
/// 62 + 8j) // 2 = 58 + 8j. A decoder that ignored the field select
/// would read row 0's top field from the top reference field, 14 + 4j.
#[test]
fn field_based_p_prediction_reads_the_selected_reference_field() -> Result<(), VideoError> {
    let reference = field_reference();
    let picture: Vec<u8> = [
        p_picture(INTERLACED, 1, 1).as_slice(),
        &slice(1, "00001 0 1 001 01 1 1 0010 0 1 010"),
        &slice(2, "00001 0 1 001 01 0 1 1 1 1 0011"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 32, false),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    expect_frame(
        &frame,
        |_, y| {
            if y < 16 {
                by_field(y, 0, |j| 153 + 2 * j, |j| 12 + 4 * j)
            } else {
                by_field(y, 16, |j| 42 + 4 * j, |j| 165 + 2 * j)
            }
        },
        |_, y| {
            if y < 8 {
                by_field(y, 0, |j| 198 - 4 * j, |j| 40 + 6 * j)
            } else {
                by_field(y, 8, |j| 64 + 6 * j, |j| 186 - 4 * j)
            }
        },
        |_, y| {
            if y < 8 {
                by_field(y, 0, |j| 34 + 8 * j, |j| 90 + 2 * j)
            } else {
                by_field(y, 8, |j| 98 + 2 * j, |j| 58 + 8 * j)
            }
        },
    );
    Ok(())
}

/// Field-based prediction in a B frame picture, both directions, each
/// field's forward and backward predictions averaged, 7.6.7.2.
///
/// The forward reference is `field_reference` and the backward one has
/// uniform fields: luminance top 50 and bottom 90, blue top 20 and
/// bottom 60, red top 220 and bottom 180. Slice 1: increment '1', Interp,
/// Not Coded '10', frame_motion_type '01', then the forward field
/// vectors of `field_based_p_prediction_reads_the_selected_reference_field`'s
/// row 0, select '1' with (0, +2) and select '0' with (0, +1), then the
/// backward ones, select '0' (top) with '1' '1' and select '1' (bottom)
/// with '1' '1'. Slice 2: increment '1', Bwd, Not Coded '010',
/// frame_motion_type '10' (Frame-based), '1' '1', the zero vector.
///
/// Row 0, the forward predictions are those of the P test, the backward
/// ones the backward reference's field of the selected parity. Top rows
/// 2j: (153 + 2j + 50) // 2 = 101.5 + j, away from zero 102 + j. Bottom
/// rows 2j + 1: (12 + 4j + 90) // 2 = 51 + 2j. Blue top (198 - 4j + 20)
/// // 2 = 109 - 2j and bottom (40 + 6j + 60) // 2 = 50 + 3j, red top (34 +
/// 8j + 220) // 2 = 127 + 4j and bottom (90 + 2j + 180) // 2 = 135 +
/// j. Row 1 copies the backward reference. A decoder that took the
/// backward field select from the forward one would average the bottom
/// field 90 into the top rows.
#[test]
fn field_based_b_prediction_averages_each_field() -> Result<(), VideoError> {
    let forward = field_reference();
    let backward = interlaced_reference(
        16,
        |row| if row.is_multiple_of(2) { 50 } else { 90 },
        |row| if row.is_multiple_of(2) { 20 } else { 60 },
        |row| if row.is_multiple_of(2) { 220 } else { 180 },
    );
    let picture: Vec<u8> = [
        b_picture(INTERLACED).as_slice(),
        &slice(1, "00001 0 1 10 01 1 1 0010 0 1 010 0 1 1 1 1 1"),
        &slice(2, "00001 0 1 010 10 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 32, false),
        &mut QuantMatrices::default(),
        Some(&forward),
        Some(&backward),
    )?;
    expect_frame(
        &frame,
        |_, y| {
            if y < 16 {
                by_field(y, 0, |j| 102 + j, |j| 51 + 2 * j)
            } else if y.is_multiple_of(2) {
                50
            } else {
                90
            }
        },
        |_, y| {
            if y < 8 {
                by_field(y, 0, |j| 109 - 2 * j, |j| 50 + 3 * j)
            } else if y.is_multiple_of(2) {
                20
            } else {
                60
            }
        },
        |_, y| {
            if y < 8 {
                by_field(y, 0, |j| 127 + 4 * j, |j| 135 + j)
            } else if y.is_multiple_of(2) {
                220
            } else {
                180
            }
        },
    );
    Ok(())
}

/// The field-in-frame vector rule of 7.6.3.1 across macroblocks: a field
/// vector's vertical component decodes against its predictor halved, the
/// predictor keeps it doubled, and Table 7-9's copy of a Frame-based
/// macroblock's PMV[0][0] into PMV[1][0] is what the next Field-based
/// macroblock's second vector decodes against.
///
/// The sequence is interlaced, 48 by 32. The reference is column uniform
/// with luminance 10 + 5y on frame row y, so top field row j is 10 + 10j,
/// blue chrominance 50 + 3y and red 200 - 2y. Slice 1, row 0. Macroblock
/// 0: '1' '001' frame_motion_type '10' (Frame-based), horizontal '1',
/// vertical '0000110' = +4. Macroblock 1: '1' '001' '01' (Field-based),
/// select '0', '1', vertical '010' = +1, select '0', '1', vertical '1'
/// = 0. Macroblock 2: '1' '001' '10', '1', '1'. Slice 2, row 1: '1' '001'
/// '10' '1' '1', increment '011' skipping one, then '001' '10' '1' '1',
/// the zero vector, which copies the reference.
///
/// 7.6.3.1. Macroblock 0's frame vector is (0, 4), PMV[0][0] = (0, 4), and
/// Table 7-9 copies it into PMV[1][0]. Macroblock 1's top vector is
/// 4 DIV 2 + 1 = 3 field rows and PMV[0][0][1] = 6, and its bottom vector
/// 4 DIV 2 + 0 = 2 against the copied PMV[1][0], and PMV[1][0][1] = 4.
/// Field-based copies nothing, Table 7-9. Macroblock 2's frame vector is
/// PMV[0][0] + 0 = (0, 6), the doubled predictor.
///
/// Luminance. Macroblock 0 reads frame row y + 2: 20 + 5y. Macroblock 1's
/// top field, frame rows 2j, from the top reference field with 3 field
/// rows, int_vec 1 and a half: (20 + 10j + 30 + 10j) // 2 = 25 + 10j. Its
/// bottom field, rows 2j + 1, from the top reference field with 2 field
/// rows: 20 + 10j. Macroblock 2 reads row y + 3: 25 + 5y. Without the
/// halving the top vector would be 5, int_vec 2 and a half, (30 + 10j +
/// 40 + 10j) // 2 = 35 + 10j. Without the PMV[1] copy
/// the bottom vector would be 0, 10 + 10j. Without the doubling
/// macroblock 2's vector would be 3, (35 + 10y) // 2.
///
/// Chrominance, 7.6.3.7. Macroblock 0's (0, 2), int_vec 1: blue 53 + 3y
/// and red 198 - 2y. Macroblock 1's top (0, 3 / 2 = 1) and bottom (0, 1),
/// both from the top chrominance field, blue 50 + 6j and red 200 - 4j, a
/// half field row down: blue (50 + 6j + 56 + 6j) // 2 = 53 + 6j and red
/// 198 - 4j on both chrominance rows 2j and 2j + 1. Macroblock 2's (0, 3),
/// int_vec 1 and a half: blue (53 + 3y + 56 + 3y) // 2 = 54.5 + 3y, away
/// from zero 55 + 3y, red (198 - 2y + 196 - 2y) // 2 = 197 - 2y.
#[test]
fn field_vectors_halve_and_double_their_predictors_across_macroblocks() -> Result<(), VideoError> {
    let reference = interlaced_reference(
        48,
        |row| 10 + 5 * u8::try_from(row).unwrap_or(0),
        |row| 50 + 3 * u8::try_from(row).unwrap_or(0),
        |row| 200 - 2 * u8::try_from(row).unwrap_or(0),
    );
    let picture: Vec<u8> = [
        p_picture(INTERLACED, 1, 1).as_slice(),
        &slice(
            1,
            "00001 0 \
             1 001 10 1 0000110 \
             1 001 01 0 1 010 0 1 1 \
             1 001 10 1 1",
        ),
        &slice(2, "00001 0 1 001 10 1 1 011 001 10 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 32, false),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    let row = |y: usize| u8::try_from(y).unwrap_or(0);
    expect_frame(
        &frame,
        |x, y| {
            if y >= 16 {
                10 + 5 * row(y)
            } else {
                match x / 16 {
                    0 => 20 + 5 * row(y),
                    1 => by_field(y, 0, |j| 25 + 10 * j, |j| 20 + 10 * j),
                    _ => 25 + 5 * row(y),
                }
            }
        },
        |x, y| {
            if y >= 8 {
                50 + 3 * row(y)
            } else {
                match x / 8 {
                    0 => 53 + 3 * row(y),
                    1 => 53 + 6 * row(y / 2),
                    _ => 55 + 3 * row(y),
                }
            }
        },
        |x, y| {
            if y >= 8 {
                200 - 2 * row(y)
            } else {
                match x / 8 {
                    0 => 198 - 2 * row(y),
                    1 => 198 - 4 * row(y / 2),
                    _ => 197 - 2 * row(y),
                }
            }
        },
    );
    Ok(())
}

/// AC4a, dual prime in a P frame picture, H.262 7.6.3.6 and 7.6.3.7 with
/// 7.6.7.4, both fields of one macroblock, luminance and chrominance.
///
/// The sequence is interlaced, 16 by 32, top_field_first 1. The
/// reference's fields differ: luminance top field row j is 10 + 6j and
/// bottom 200 - 4j, blue top 40 + 8j and bottom 180 - 6j, red top 100 +
/// 4j and bottom 20 + 10j. Slice 1, row 0: increment '1', MC, Not Coded
/// '001', frame_motion_type '11' (Dual-Prime, Table 6-17,
/// motion_vector_count 1, mv_format Field, dmv 1), no
/// motion_vertical_field_select, then 6.2.5.2.1's order: horizontal
/// motion_code '1' = 0, dmvector[0] '0' = 0 (Table B.11), vertical
/// motion_code '0010' = +2, dmvector[1] '10' = +1. Slice 2, row 1:
/// '1' '001' '10' '1' '1', a Frame-based zero vector copying the
/// reference.
///
/// 7.6.3.1, field-in-frame: vector'[0][0] = (0, 0 DIV 2 + 2) = (0, 2)
/// field rows. 7.6.3.6 with Table 7-11 for picture_structure 11 and
/// top_field_first 1, and Table 7-12. The top field's opposite parity
/// vector, vector'[2][0], has parity_ref 1 and parity_pred 0, m[1][0] =
/// 1 and e[1][0] = -1: (0 * 1 // 2 + 0, 2 * 1 // 2 - 1 + 1) = (0, 1). The
/// bottom field's, vector'[3][0], has m[0][1] = 3 and e[0][1] = +1:
/// (0, 6 // 2 + 1 + 1) = (0, 5).
///
/// Luminance, field rows j = 0 to 7. The top field, frame rows 2j: same
/// parity from the top field with (0, 2), 10 + 6(j + 1) = 16 + 6j, and
/// opposite parity from the bottom field with (0, 1), (200 - 4j + 196 -
/// 4j) // 2 = 198 - 4j, averaged (16 + 6j + 198 - 4j) // 2 = 107 + j. The
/// bottom field, rows 2j + 1: same parity from the bottom field with
/// (0, 2), 196 - 4j, and opposite parity from the top field with (0, 5),
/// int_vec 2 and a half, (22 + 6j + 28 + 6j) // 2 = 25 + 6j, averaged
/// (221 + 2j) // 2 = 110.5 + j, away from zero 111 + j.
///
/// Chrominance, 7.6.3.7 applied to each derived vector: same parity
/// (0, 2 / 2) = (0, 1), the top field's opposite (0, 1 / 2) = (0, 0) and
/// the bottom field's (0, 5 / 2) = (0, 2), chroma field rows j = 0 to 3.
/// Top field, chrominance rows 2j: blue same (40 + 8j + 48 + 8j) // 2 =
/// 44 + 8j and opposite 180 - 6j, averaged (224 + 2j) // 2 = 112 + j, red
/// same (100 + 4j + 104 + 4j) // 2 = 102 + 4j and opposite 20 + 10j,
/// averaged (122 + 14j) // 2 = 61 + 7j. Bottom field, rows 2j + 1: blue
/// same (180 - 6j + 174 - 6j) // 2 = 177 - 6j and opposite 40 + 8(j + 1)
/// = 48 + 8j, averaged (225 + 2j) // 2 = 113 + j, red same (20 + 10j + 30 +
/// 10j) // 2 = 25 + 10j and opposite 104 + 4j, averaged (129 + 14j) //
/// 2 = 65 + 7j.
///
/// The wrong implementations this rejects. Chroma scaled before the
/// derivation derives the top field's opposite vector from (0, 1) as
/// (0, 1 // 2 - 1 + 1) = (0, 1), blue top 111 + j, and the bottom
/// field's as (0, 3 // 2 + 2) = (0, 4), blue bottom 117 + j. The bottom
/// field given vector'[2] reads its opposite parity with (0, 1), luminance
/// bottom (196 - 4j + 13 + 6j) // 2 = 105 + j. The planes swapped, same
/// parity read from the opposite field and opposite from the same, give
/// luminance top (196 - 4j + 13 + 6j) // 2 = 105 + j and bottom (16 + 6j +
/// 190 - 4j) // 2 = 103 + j.
#[test]
fn dual_prime_predicts_both_fields_of_a_p_frame_macroblock() -> Result<(), VideoError> {
    let rule = |top: fn(u8) -> u8, bottom: fn(u8) -> u8| {
        move |row: usize| {
            let j = u8::try_from(row / 2).unwrap_or(0);
            if row.is_multiple_of(2) {
                top(j)
            } else {
                bottom(j)
            }
        }
    };
    let luma_rule = rule(|j| 10 + 6 * j, |j| 200 - 4 * j);
    let cb_rule = rule(|j| 40 + 8 * j, |j| 180 - 6 * j);
    let cr_rule = rule(|j| 100 + 4 * j, |j| 20 + 10 * j);
    let reference = interlaced_reference(16, luma_rule, cb_rule, cr_rule);
    let picture: Vec<u8> = [
        p_picture(INTERLACED, 1, 1).as_slice(),
        &slice(1, "00001 0 1 001 11 1 0 0010 10"),
        &slice(2, "00001 0 1 001 10 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 32, false),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    expect_frame(
        &frame,
        |_, y| {
            if y < 16 {
                by_field(y, 0, |j| 107 + j, |j| 111 + j)
            } else {
                luma_rule(y)
            }
        },
        |_, y| {
            if y < 8 {
                by_field(y, 0, |j| 112 + j, |j| 113 + j)
            } else {
                cb_rule(y)
            }
        },
        |_, y| {
            if y < 8 {
                by_field(y, 0, |j| 61 + 7 * j, |j| 65 + 7 * j)
            } else {
                cr_rule(y)
            }
        },
    );
    Ok(())
}

/// The reference of the dual-prime tests, frame row `row`: luminance top
/// field row j is 10 + 6j and bottom 200 - 4j.
fn dual_prime_luma(row: usize) -> u8 {
    let j = u8::try_from(row / 2).unwrap_or(0);
    if row.is_multiple_of(2) {
        10 + 6 * j
    } else {
        200 - 4 * j
    }
}

/// Blue chrominance of the dual-prime reference: top 40 + 8j, bottom
/// 180 - 6j.
fn dual_prime_cb(row: usize) -> u8 {
    let j = u8::try_from(row / 2).unwrap_or(0);
    if row.is_multiple_of(2) {
        40 + 8 * j
    } else {
        180 - 6 * j
    }
}

/// Red chrominance of the dual-prime reference: top 100 + 4j, bottom
/// 20 + 10j.
fn dual_prime_cr(row: usize) -> u8 {
    let j = u8::try_from(row / 2).unwrap_or(0);
    if row.is_multiple_of(2) {
        100 + 4 * j
    } else {
        20 + 10 * j
    }
}

/// AC4a with top_field_first 0, where Table 7-11 swaps the field
/// distances of a frame picture: m[1][0] = 3 and m[0][1] = 1.
///
/// The stream is `dual_prime_predicts_both_fields_of_a_p_frame_macroblock`'s
/// with a coding extension whose top_field_first is 0: identifier 1000,
/// f_codes 0001 0001 1111 1111, intra_dc_precision 00, picture_structure
/// 11, top_field_first 0, frame_pred_frame_dct 0, and every later flag 0.
/// The reference is the same, and vector'[0][0] is again (0, 2) with
/// dmvector (0, +1).
///
/// 7.6.3.6. The top field's vector'[2][0], m[1][0] = 3 and e[1][0] = -1:
/// (0, 6 // 2 - 1 + 1) = (0, 3). The bottom field's vector'[3][0],
/// m[0][1] = 1 and e[0][1] = +1: (0, 2 // 2 + 1 + 1) = (0, 3).
///
/// Luminance. Top field: same parity T(j + 1) = 16 + 6j, opposite parity
/// from the bottom field with (0, 3), int_vec 1 and a half, (196 - 4j +
/// 192 - 4j) // 2 = 194 - 4j, averaged (210 + 2j) // 2 = 105 + j. Bottom
/// field: same parity 196 - 4j, opposite from the top field with (0, 3),
/// (16 + 6j + 22 + 6j) // 2 = 19 + 6j, averaged (215 + 2j) // 2 = 107.5 +
/// j, away from zero 108 + j. A decoder that read top_field_first as 1
/// would give the other test's 107 + j and 111 + j.
///
/// Chrominance, 7.6.3.7: same parity (0, 1) and both opposite vectors
/// (0, 3 / 2) = (0, 1), every prediction a half field row down. Top
/// rows: blue same 44 + 8j and opposite (180 - 6j + 174 - 6j) // 2 =
/// 177 - 6j, averaged (221 + 2j) // 2 = 110.5 + j, 111 + j. Red same 102 +
/// 4j and opposite (20 + 10j + 30 + 10j) // 2 = 25 + 10j, averaged (127 +
/// 14j) // 2 = 63.5 + 7j, 64 + 7j. The bottom rows average the same two
/// predictions with the roles exchanged, so they hold the same values.
#[test]
fn dual_prime_follows_top_field_first_zero() -> Result<(), VideoError> {
    let reference = interlaced_reference(16, dual_prime_luma, dual_prime_cb, dual_prime_cr);
    let picture: Vec<u8> = [
        P_PICTURE_HEADER.as_slice(),
        &EXTENSION,
        &packed("1000 0001 0001 1111 1111 00 11 0 0 0 0 0 0 0 0 0 0"),
        &slice(1, "00001 0 1 001 11 1 0 0010 10"),
        &slice(2, "00001 0 1 001 10 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(16, 32, false),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    expect_frame(
        &frame,
        |_, y| {
            if y < 16 {
                by_field(y, 0, |j| 105 + j, |j| 108 + j)
            } else {
                dual_prime_luma(y)
            }
        },
        |_, y| {
            if y < 8 {
                111 + row_j(y)
            } else {
                dual_prime_cb(y)
            }
        },
        |_, y| {
            if y < 8 {
                64 + 7 * row_j(y)
            } else {
                dual_prime_cr(y)
            }
        },
    );
    Ok(())
}

/// The field row j of frame row `row`, row / 2.
fn row_j(row: usize) -> u8 {
    u8::try_from(row / 2).unwrap_or(0)
}

/// A B picture's header and coding extension with the f_codes given.
fn b_picture_with(coding: Coding, f_code: [[u32; 2]; 2]) -> Vec<u8> {
    [
        B_PICTURE_HEADER.as_slice(),
        &coding_extension_with(coding, f_code),
    ]
    .concat()
}

/// A B picture whose forward f_codes are 3 and backward f_codes 2, so
/// each direction's motion_residual is read in its own r_size, 6.2.5.2.1
/// and 6.3.17.3, and every non-zero motion_code carries a non-zero residual.
///
/// The references are `forward_bands(2)` and `backward_bands(2)`. Bits
/// after the slice start code: quantiser_scale_code 00001,
/// extra_bit_slice 0. Macroblock 0: increment '1', Interp, Not Coded
/// '10', forward horizontal motion_code '010' = +1 with r_size 3 - 1 = 2
/// residual bits '10' = 2, forward vertical '1' = 0, backward horizontal
/// '010' = +1 with r_size 2 - 1 = 1 residual bit '1' = 1, backward
/// vertical '1'. Macroblock 1: '1' '10', forward horizontal '011' = -1
/// with '10', vertical '1', backward horizontal '011' = -1 with '1',
/// vertical '1'.
///
/// 7.6.3.1. Forward, f = 4: macroblock 0's delta is ((1 - 1) * 4) + 2 +
/// 1 = 3, vector 3, and macroblock 1's -3, 3 - 3 = 0. Backward, f = 2:
/// macroblock 0's delta is ((1 - 1) * 2) + 1 + 1 = 2, vector 2, and
/// macroblock 1's -2, 0.
///
/// Luminance. Macroblock 0, forward (3, 0), int_vec 1 and a half,
/// (F[x + 1] + F[x + 2]) // 2: 100 for columns 0 to 13, (100 + 120) // 2
/// = 110 at 14 and 120 at 15. Backward (2, 0), B[x + 1]: 51, then 61 at
/// 15. Averages (100 + 51) // 2 = 75.5, 76, at 14 (110 + 51) // 2 =
/// 80.5, 81, and at 15 (120 + 61) // 2 = 90.5, 91. Macroblock 1, both
/// vectors zero: (120 + 61) // 2 = 91.
///
/// Chrominance, 7.6.3.7: forward (3 / 2, 0) = (1, 0) and backward
/// (1, 0), half samples, then (0, 0). Blue macroblock 0: forward 60, and
/// (60 + 70) // 2 = 65 at column 7, backward 31, averages 46 and 48.
/// Macroblock 1: (70 + 31) // 2 = 51. Red 161. A decoder that read the
/// backward residual in the forward r_size would take two residual bits,
/// '11', and misread every later field.
#[test]
fn b_directions_read_their_own_f_codes() -> Result<(), VideoError> {
    let forward = forward_bands(2);
    let backward = backward_bands(2);
    let picture: Vec<u8> = [
        b_picture_with(PLAIN, [[3, 3], [2, 2]]).as_slice(),
        &slice(1, "00001 0 1 10 010 10 1 010 1 1 1 10 011 10 1 011 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(32, 16, true),
        &mut QuantMatrices::default(),
        Some(&forward),
        Some(&backward),
    )?;
    expect_frame(
        &frame,
        |x, _| match x {
            0..=13 => 76,
            14 => 81,
            _ => 91,
        },
        |x, _| match x {
            0..=6 => 46,
            7 => 48,
            _ => 51,
        },
        |_, _| 161,
    );
    Ok(())
}

/// A B picture that predicts forward alone may carry the backward
/// f_codes 15, 6.3.10 setting no B picture rule and Table 7-8 keeping 15
/// for an f_code not used, and decodes.
///
/// The references are `forward_bands(2)` and `backward_bands(2)`, the
/// f_codes 1 forward and 15 backward. Macroblock 0: increment '1', Fwd,
/// Not Coded '0010', horizontal '0010' = +2 and vertical '1', vector
/// (2, 0). Macroblock 1: '1' '0010', horizontal '0011' = -2, 2 - 2 = 0,
/// vertical '1'. Luminance F[x + 1], 100 then 120 at column 15, and 120
/// over macroblock 1. Blue, the chrominance vector (1, 0): 60, (60 + 70)
/// // 2 = 65 at column 7, then 70. Red 120. No sample reads the backward
/// reference.
#[test]
fn a_forward_only_b_picture_may_leave_its_backward_f_codes_at_15() -> Result<(), VideoError> {
    let forward = forward_bands(2);
    let backward = backward_bands(2);
    let picture: Vec<u8> = [
        b_picture_with(PLAIN, [[1, 1], [15, 15]]).as_slice(),
        &slice(1, "00001 0 1 0010 0010 1 1 0010 0011 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(32, 16, true),
        &mut QuantMatrices::default(),
        Some(&forward),
        Some(&backward),
    )?;
    expect_frame(
        &frame,
        |x, _| if x < 15 { 100 } else { 120 },
        |x, _| match x {
            0..=6 => 60,
            7 => 65,
            _ => 70,
        },
        |_, _| 120,
    );
    Ok(())
}

/// A P picture ignores the `backward` argument, 7.6.2.2: the stream of
/// `a_p_macroblock_predicts_half_samples_and_adds_a_non_intra_residual`
/// decoded with a distinct uniform 7 backward frame gives that test's
/// samples, worked there: luminance 106 on rows 0 to 7 of columns 0 to
/// 7, 100 elsewhere in columns 0 to 14, 125 at column 15 and 149 after
/// it, blue 60 then 200 and red 120. A decoder that read the backward
/// frame would show 7 or an average with it.
#[test]
fn a_p_picture_ignores_the_backward_reference() -> Result<(), VideoError> {
    let reference = reference_b()?;
    let distinct = band_reference(2, (7, 0), (7, 0), (7, 0));
    let picture: Vec<u8> = [
        p_picture(PLAIN, 1, 1).as_slice(),
        &slice(
            1,
            "00001 0 \
             1 00010 10000 010 1 1010 1 0 10 \
             1 001 011 1",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(32, 16, true),
        &mut QuantMatrices::default(),
        Some(&reference),
        Some(&distinct),
    )?;
    expect_frame(
        &frame,
        |x, y| {
            if y < 8 && x < 8 {
                106
            } else if x < 15 {
                100
            } else if x == 15 {
                125
            } else {
                149
            }
        },
        |x, _| if x < 8 { 60 } else { 200 },
        |_, _| 120,
    );
    Ok(())
}

/// Skipped B macroblocks after a forward-only and after a backward-only
/// macroblock keep that one direction, 7.6.6.4, with the vector PMV[0][s]
/// of that direction.
///
/// The first picture is 48 by 16 with `forward_bands(3)` and
/// `backward_bands(3)`. Macroblock 0: increment '1', Fwd, Not Coded
/// '0010', horizontal '0010' = +2, vertical '1', so (2, 0) and PMV[0][0]
/// = (2, 0). Increment '011' skips macroblock 1. Macroblock 2: '0010',
/// horizontal '0011' = -2, 0, vertical '1'. Luminance: macroblock 0
/// F[x + 1], 100 then 120 at column 15. Macroblock 1, forward alone with
/// (2, 0): 120, then F[32] = 140 at column 31. Macroblock 2: 140. Blue,
/// the chrominance vector (1, 0) for macroblocks 0 and 1: 60, 65 at
/// column 7, 70, (70 + 80) // 2 = 75 at column 15, then 80. Red 120. A
/// skip that averaged in the backward reference would give (120 + 61) //
/// 2 = 91.
///
/// The second picture has no forward reference. Macroblock 0: '1', Bwd,
/// Not Coded '010', horizontal '0010' = +2, vertical '1', PMV[0][1] =
/// (2, 0). Increment '011' skips macroblock 1. Macroblock 2: '010',
/// horizontal '0011', 0, vertical '1'. Luminance: B[x + 1], 51 then 61 at
/// column 15, macroblock 1 61 then B[32] = 71 at column 31, macroblock 2
/// 71. Blue 31 and red 201. A skip that predicted forward would find no
/// forward reference, and one that took PMV[0][0] for the backward vector
/// would give 61 at column 31.
#[test]
fn a_skipped_b_macroblock_keeps_a_single_direction() -> Result<(), VideoError> {
    let forward = forward_bands(3);
    let backward = backward_bands(3);
    let picture: Vec<u8> = [
        b_picture(PLAIN).as_slice(),
        &slice(1, "00001 0 1 0010 0010 1 011 0010 0011 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 16, true),
        &mut QuantMatrices::default(),
        Some(&forward),
        Some(&backward),
    )?;
    expect_frame(
        &frame,
        |x, _| match x {
            0..=14 => 100,
            15..=30 => 120,
            _ => 140,
        },
        |x, _| match x {
            0..=6 => 60,
            7 => 65,
            8..=14 => 70,
            15 => 75,
            _ => 80,
        },
        |_, _| 120,
    );

    let picture: Vec<u8> = [
        b_picture(PLAIN).as_slice(),
        &slice(1, "00001 0 1 010 0010 1 011 010 0011 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 16, true),
        &mut QuantMatrices::default(),
        None,
        Some(&backward),
    )?;
    expect_frame(
        &frame,
        |x, _| match x {
            0..=14 => 51,
            15..=30 => 61,
            _ => 71,
        },
        |_, _| 31,
        |_, _| 201,
    );
    Ok(())
}

/// A skipped B macroblock after a Field-based macroblock whose two field
/// vectors differ predicts Frame-based with PMV[0][s], the first field
/// vector's predictor, 7.6.6.4, since Table 7-9 copies nothing after
/// Field-based.
///
/// The sequence is interlaced, 48 by 32. The forward reference is
/// column banded and row uniform: luminance 100, 120 and 140 per
/// macroblock band, blue 60, 70 and 80 per 8 columns, red 120. The
/// backward reference is 51, 61 and 71, blue 31 and red 201. Slice 1:
/// macroblock 0, increment '1', Fwd, Not Coded '0010',
/// frame_motion_type '01', select '0', horizontal '0010' = +2, vertical
/// '1', select '1', horizontal '0000110' = +4, vertical '1'. PMV[0][0] =
/// (2, 0) and PMV[1][0] = (4, 0). Increment '011' skips macroblock 1.
/// Macroblock 2: '0010', frame_motion_type '10', horizontal '0011' = -2,
/// 0, vertical '1'. Slice 2: '1' '0010' '10' '1' '1', a skip by '011',
/// then '0010' '10' '1' '1', every vector zero, copying the forward
/// reference.
///
/// Luminance, row 0. Macroblock 0's top field rows, the even rows, read
/// F[x + 1]: 100, 120 at column 15. Its bottom field rows, the odd rows,
/// read F[x + 2]: 100, 120 at columns 14 and 15. Macroblock 1, forward
/// alone with (2, 0): 120, 140 at column 31. Macroblock 2: 140. A skip
/// that read PMV[1][0] = (4, 0) would give 140 at column 30.
///
/// Blue, row 0, 7.6.3.7: macroblock 0's top vector (1, 0) on even rows,
/// (Cb[x] + Cb[x + 1]) // 2, 60 and 65 at column 7, and bottom (2, 0) on
/// odd rows, Cb[x + 1], 60 and 70 at column 7. Macroblock 1 (1, 0): 70
/// and 75 at column 15. Macroblock 2: 80. Red 120.
#[test]
fn a_skipped_b_macroblock_after_field_vectors_takes_the_first_predictor() -> Result<(), VideoError>
{
    let forward = interlaced_bands((100, 20), (60, 10), (120, 0));
    let backward = interlaced_bands((51, 10), (31, 0), (201, 0));
    let picture: Vec<u8> = [
        b_picture(INTERLACED).as_slice(),
        &slice(
            1,
            "00001 0 1 0010 01 0 0010 1 1 0000110 1 011 0010 10 0011 1",
        ),
        &slice(2, "00001 0 1 0010 10 1 1 011 0010 10 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 32, false),
        &mut QuantMatrices::default(),
        Some(&forward),
        Some(&backward),
    )?;
    let band = |x: usize, base: u8, step: u8, size: usize| {
        base + step * u8::try_from(x / size).unwrap_or(0)
    };
    expect_frame(
        &frame,
        |x, y| match (y, x) {
            (16.., _) => band(x, 100, 20, 16),
            (_, 15) => 120,
            (_, 14) if y % 2 == 1 => 120,
            (_, 0..=15) => 100,
            (_, 16..=30) => 120,
            _ => 140,
        },
        |x, y| match (y, x) {
            (8.., _) => band(x, 60, 10, 8),
            (_, 7) if y % 2 == 1 => 70,
            (_, 7) => 65,
            (_, 0..=7) => 60,
            (_, 8..=14) => 70,
            (_, 15) => 75,
            _ => 80,
        },
        |_, _| 120,
    );
    Ok(())
}

/// A 48 by 32 interlaced reference, row uniform, banded by column as
/// `band_reference`: luminance `luma.0 + luma.1 * (x / 16)` and each
/// chrominance plane `base + step * (x / 8)`.
fn interlaced_bands(luma: (u8, u8), cb: (u8, u8), cr: (u8, u8)) -> Frame {
    let band = |(base, step): (u8, u8), width: usize, size: usize, rows: usize| -> Vec<u8> {
        (0..width * rows)
            .map(|index| base + step * u8::try_from((index % width) / size).unwrap_or(0))
            .collect()
    };
    Frame {
        width: 48,
        height: 32,
        y: band(luma, 48, 16, 32),
        cb: band(cb, 24, 8, 16),
        cr: band(cr, 24, 8, 16),
    }
}

/// Dual prime with an odd horizontal vector and a horizontal
/// differential, 7.6.3.6 with Tables 7-11 and 7-12, top_field_first 1.
///
/// The sequence is interlaced, 32 by 32. The reference varies by column
/// and field row: luminance top field Lt(x, j) = 10 + 2x + 4j and bottom
/// Lb(x, j) = 200 - 4x - 2j, blue top 40 + 4x + 2j and bottom 180 - 6x -
/// 2j, red top 100 + 2x and bottom 30 + 6x, x the column and j the field
/// row. Slice 1, row 0: macroblock 0, increment '1', MC, Not Coded '001',
/// frame_motion_type '11', horizontal motion_code '00010' = +3,
/// dmvector[0] '11' = -1, vertical '1' = 0, dmvector[1] '10' = +1.
/// Macroblock 1: '1' '001' '10', horizontal '00011' = -3, which against
/// PMV[0][0][0] = 3 is 0, vertical '1' against PMV[0][0][1] = 0, so it
/// copies the reference. Slice 2, row 1: '1' '001' '10' '1' '1' twice,
/// copies too.
///
/// 7.6.3.6. vector'[0][0] = (3, 0). The top field's vector'[2][0], m = 1
/// and e = -1: horizontal (3 * 1) // 2 - 1 = 1.5, away from zero 2, then
/// 2 - 1 = 1, vertical 0 // 2 - 1 + 1 = 0, so (1, 0). The bottom field's
/// vector'[3][0], m = 3 and e = +1: horizontal 9 // 2 = 4.5, 5, then
/// 5 - 1 = 4, vertical 0 + 1 + 1 = 2, so (4, 2).
///
/// Luminance, macroblock 0, columns x 0 to 15 and field rows j 0 to 7.
/// Top field, rows 2j: same parity, Lt with (3, 0), int_vec 1 and a half,
/// (Lt(x + 1, j) + Lt(x + 2, j)) // 2 = (26 + 4x + 8j) // 2 = 13 + 2x +
/// 4j. Opposite parity, Lb with (1, 0), (Lb(x, j) + Lb(x + 1, j)) // 2 =
/// (396 - 8x - 4j) // 2 = 198 - 4x - 2j. Averaged (211 - 2x + 2j) // 2 =
/// 105.5 - x + j, away from zero 106 - x + j. Bottom field, rows 2j + 1:
/// same parity, Lb with (3, 0), (Lb(x + 1, j) + Lb(x + 2, j)) // 2 = 194 -
/// 4x - 2j. Opposite parity, Lt with (4, 2), int_vec (2, 1), Lt(x + 2,
/// j + 1) = 18 + 2x + 4j. Averaged (212 - 2x + 2j) // 2 = 106 - x + j.
///
/// Chrominance, 7.6.3.7: same parity (3 / 2, 0) = (1, 0), the top
/// field's opposite (1 / 2, 0) = (0, 0) and the bottom field's (2, 1),
/// columns x 0 to 7 and chroma field rows j 0 to 3. Top rows: blue same
/// (40 + 4x + 2j + 44 + 4x + 2j) // 2 = 42 + 4x + 2j, opposite 180 - 6x -
/// 2j, averaged (222 - 2x) // 2 = 111 - x. Red same (100 + 2x + 102 + 2x)
/// // 2 = 101 + 2x, opposite 30 + 6x, averaged (131 + 8x) // 2 = 65.5 +
/// 4x, 66 + 4x. Bottom rows: blue same (180 - 6x - 2j + 174 - 6x - 2j) //
/// 2 = 177 - 6x - 2j, opposite (2, 1), int_vec (1, 0) and a vertical
/// half, (44 + 4x + 2j + 46 + 4x + 2j) // 2 = 45 + 4x + 2j, averaged
/// (222 - 2x) // 2 = 111 - x. Red same (30 + 6x + 36 + 6x) // 2 = 33 +
/// 6x, opposite 102 + 2x, averaged (135 + 8x) // 2 = 67.5 + 4x, 68 + 4x.
///
/// A decoder that dropped dmvector[0] would derive (2, 0) and (5, 2):
/// luminance top (209 - 2x + 2j) // 2, 105 - x + j, and bottom with
/// (Lt(x + 2, j + 1) + Lt(x + 3, j + 1)) // 2 = 19 + 2x + 4j, (213 - 2x +
/// 2j) // 2, 107 - x + j.
#[test]
fn dual_prime_derives_an_odd_horizontal_vector_with_its_differential() -> Result<(), VideoError> {
    let column = |x: usize| u8::try_from(x).unwrap_or(0);
    let field_row = |y: usize| u8::try_from(y / 2).unwrap_or(0);
    let reference_luma = |x: usize, y: usize| {
        let (c, j) = (column(x), field_row(y));
        if y.is_multiple_of(2) {
            10 + 2 * c + 4 * j
        } else {
            200 - 4 * c - 2 * j
        }
    };
    let reference_cb = |x: usize, y: usize| {
        let (c, j) = (column(x), field_row(y));
        if y.is_multiple_of(2) {
            40 + 4 * c + 2 * j
        } else {
            180 - 6 * c - 2 * j
        }
    };
    let reference_cr = |x: usize, y: usize| {
        let c = column(x);
        if y.is_multiple_of(2) {
            100 + 2 * c
        } else {
            30 + 6 * c
        }
    };
    let reference = Frame {
        width: 32,
        height: 32,
        y: (0..32 * 32)
            .map(|index| reference_luma(index % 32, index / 32))
            .collect(),
        cb: (0..16 * 16)
            .map(|index| reference_cb(index % 16, index / 16))
            .collect(),
        cr: (0..16 * 16)
            .map(|index| reference_cr(index % 16, index / 16))
            .collect(),
    };
    let picture: Vec<u8> = [
        p_picture(INTERLACED, 1, 1).as_slice(),
        &slice(1, "00001 0 1 001 11 00010 11 1 10 1 001 10 00011 1"),
        &slice(2, "00001 0 1 001 10 1 1 1 001 10 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(32, 32, false),
        &mut QuantMatrices::default(),
        Some(&reference),
        None,
    )?;
    expect_frame(
        &frame,
        |x, y| {
            if x < 16 && y < 16 {
                106 - column(x) + field_row(y)
            } else {
                reference_luma(x, y)
            }
        },
        |x, y| {
            if x < 8 && y < 8 {
                111 - column(x)
            } else {
                reference_cb(x, y)
            }
        },
        |x, y| {
            if x < 8 && y < 8 {
                if y.is_multiple_of(2) {
                    66 + 4 * column(x)
                } else {
                    68 + 4 * column(x)
                }
            } else {
                reference_cr(x, y)
            }
        },
    );
    Ok(())
}

/// A skipped B macroblock after a Field-based macroblock with a non-zero
/// vertical field vector predicts with the frame vector its predictor
/// holds, 7.6.6.4, which 7.6.3.1 doubled into frame rows.
///
/// The sequence is interlaced, 48 by 32. The forward reference is
/// column uniform and varies by row: luminance 10 + 5y on frame row y,
/// so top field row j is 10 + 10j and bottom field row j is 15 + 10j,
/// blue chrominance 50 + 3y and red 200 - 2y. The backward reference is
/// uniform, 51, 31 and 201, and no sample reads it. Slice 1: macroblock
/// 0, increment '1', Fwd, Not Coded '0010', frame_motion_type '01',
/// select '0', horizontal '1', vertical '0010' = +2, select '1',
/// horizontal '1', vertical '0010' = +2. Increment '011' skips
/// macroblock 1. Macroblock 2: '0010', frame_motion_type '10',
/// horizontal '1', vertical '0000111' = -4. Slice 2: '1' '0010' '10'
/// '1' '1', a skip by '011', then '0010' '10' '1' '1', every vector
/// zero, copying the reference.
///
/// 7.6.3.1, field-in-frame: each field vector is 0 DIV 2 + 2 = 2 field
/// rows, v = 2, and PMV[0][0][1] = 2v = 4. The skip takes the frame
/// vector (0, 4), 7.6.6.4. Macroblock 2's frame vector is 4 - 4 = 0.
///
/// Luminance, row 0. Macroblock 0's top field from the top reference
/// field one field row down, 10 + 10(j + 1) = 20 + 10j on frame row 2j,
/// and its bottom field from the bottom reference field, 15 + 10(j + 1)
/// = 25 + 10j on frame row 2j + 1, both 20 + 5y. Macroblock 1 with
/// (0, 2v) = (0, 4), two frame rows down: 10 + 5(y + 2) = 20 + 5y. With
/// (0, v) = (0, 2) it would read one row down, 15 + 5y, and with (0, 0)
/// 10 + 5y. Macroblock 2 copies, 10 + 5y.
///
/// Chrominance, 7.6.3.7. Macroblock 0's field vectors scale to (0, 1),
/// half a chrominance field row: top (50 + 6j + 56 + 6j) // 2 = 53 + 6j
/// and bottom (53 + 6j + 59 + 6j) // 2 = 56 + 6j, both 53 + 3y on
/// chrominance row y, red top (200 - 4j + 196 - 4j) // 2 = 198 - 4j and
/// bottom (198 - 4j + 194 - 4j) // 2 = 196 - 4j, both 198 - 2y.
/// Macroblock 1's (0, 4) scales to (0, 2), one chrominance row: blue
/// 53 + 3y and red 198 - 2y. (0, 2) would scale to (0, 1), blue (103 +
/// 6y) // 2 = 51.5 + 3y, 52 + 3y, and red (398 - 4y) // 2 = 199 - 2y,
/// and (0, 0) would copy 50 + 3y and 200 - 2y. Macroblock 2 copies.
#[test]
fn a_skipped_b_macroblock_doubles_a_field_vertical_vector() -> Result<(), VideoError> {
    let row = |y: usize| u8::try_from(y).unwrap_or(0);
    let forward = interlaced_reference(
        48,
        |y| 10 + 5 * row(y),
        |y| 50 + 3 * row(y),
        |y| 200 - 2 * row(y),
    );
    let backward = interlaced_bands((51, 0), (31, 0), (201, 0));
    let picture: Vec<u8> = [
        b_picture(INTERLACED).as_slice(),
        &slice(
            1,
            "00001 0 1 0010 01 0 1 0010 1 1 0010 011 0010 10 1 0000111",
        ),
        &slice(2, "00001 0 1 0010 10 1 1 011 0010 10 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = decode_picture(
        &picture,
        &sequence(48, 32, false),
        &mut QuantMatrices::default(),
        Some(&forward),
        Some(&backward),
    )?;
    expect_frame(
        &frame,
        |x, y| {
            if y < 16 && x < 32 {
                20 + 5 * row(y)
            } else {
                10 + 5 * row(y)
            }
        },
        |x, y| {
            if y < 8 && x < 16 {
                53 + 3 * row(y)
            } else {
                50 + 3 * row(y)
            }
        },
        |x, y| {
            if y < 8 && x < 16 {
                198 - 2 * row(y)
            } else {
                200 - 2 * row(y)
            }
        },
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Slice 5: field pictures, picture_structure 01 and 10.
// ---------------------------------------------------------------------------

/// picture_structure 01, the top field, Table 6-14.
const TOP: &str = "01";

/// picture_structure 10, the bottom field, Table 6-14.
const BOTTOM: &str = "10";

/// The picture coding extension of a field picture, 6.2.3.1, bits after
/// its start code: identifier 1000, the four f_codes, intra_dc_precision
/// 00, picture_structure `structure`, top_field_first 0, which 6.3.10
/// requires in a field picture, frame_pred_frame_dct 0, which it also
/// requires, concealment_motion_vectors, q_scale_type 0, intra_vlc_format
/// 0, alternate_scan 0, repeat_first_field 0, which a field picture
/// requires, chroma_420_type 0 equal to progressive_frame, progressive_frame
/// 0, which 6.3.10 requires of every field picture because a progressive
/// frame is a frame picture, and composite_display_flag 0. That is 34
/// bits, so six zero bits pad it to five bytes.
fn field_extension(f_code: [[u32; 2]; 2], structure: &str, concealment: bool) -> Vec<u8> {
    let [[f00, f01], [f10, f11]] = f_code;
    let cmv = if concealment { "1" } else { "0" };
    let fields = format!(
        "1000 {f00:04b} {f01:04b} {f10:04b} {f11:04b} 00 {structure} 0 0 {cmv} 0 0 0 0 0 0 0"
    );
    [EXTENSION.as_slice(), &packed(&fields)].concat()
}

/// An I field picture's header and coding extension, every f_code 15 as
/// 6.3.10 requires without concealment vectors.
fn i_field(structure: &str) -> Vec<u8> {
    [
        PICTURE_HEADER.as_slice(),
        &field_extension([[15, 15], [15, 15]], structure, false),
    ]
    .concat()
}

/// A P field picture's header and coding extension: forward f_codes 1,
/// backward 15 as 6.3.10 requires.
fn p_field(structure: &str) -> Vec<u8> {
    [
        P_PICTURE_HEADER.as_slice(),
        &field_extension([[1, 1], [15, 15]], structure, false),
    ]
    .concat()
}

/// A B field picture's header and coding extension, every f_code 1.
fn b_field(structure: &str) -> Vec<u8> {
    [
        B_PICTURE_HEADER.as_slice(),
        &field_extension([[1, 1], [1, 1]], structure, false),
    ]
    .concat()
}

/// The parity of frame row `y`: even rows are the top field, 6.1.1.3.
fn parity_of(y: usize) -> FieldParity {
    if y.is_multiple_of(2) {
        FieldParity::Top
    } else {
        FieldParity::Bottom
    }
}

/// A `width` by `height` frame built from per field rules: `luma(x, p, l)`
/// is the luminance sample at column x of field line l of field p, frame
/// row 2 l for the top field and 2 l + 1 for the bottom, and `cb` and
/// `cr` the same for the chrominance planes, half the width and height.
fn field_frame(
    width: usize,
    height: usize,
    luma: impl Fn(usize, FieldParity, usize) -> u8,
    cb: impl Fn(usize, FieldParity, usize) -> u8,
    cr: impl Fn(usize, FieldParity, usize) -> u8,
) -> Frame {
    let plane = |w: usize, h: usize, rule: &dyn Fn(usize, FieldParity, usize) -> u8| -> Vec<u8> {
        (0..w * h)
            .map(|index| {
                let (x, y) = (index % w, index / w);
                rule(x, parity_of(y), y / 2)
            })
            .collect()
    };
    Frame {
        width,
        height,
        y: plane(width, height, &luma),
        cb: plane(width / 2, height / 2, &cb),
        cr: plane(width / 2, height / 2, &cr),
    }
}

/// Asserts every sample of `frame` against per field rules, as
/// `field_frame` reads them.
fn expect_fields(
    frame: &Frame,
    luma_rule: impl Fn(usize, FieldParity, usize) -> u8,
    cb_rule: impl Fn(usize, FieldParity, usize) -> u8,
    cr_rule: impl Fn(usize, FieldParity, usize) -> u8,
) {
    expect_frame(
        frame,
        |x, y| luma_rule(x, parity_of(y), y / 2),
        |x, y| cb_rule(x, parity_of(y), y / 2),
        |x, y| cr_rule(x, parity_of(y), y / 2),
    );
}

/// The error a test returns when a field decodes to the wrong outcome.
fn wrong_outcome(reason: &'static str) -> VideoError {
    VideoError::Malformed {
        structure: "the field picture test",
        reason,
    }
}

/// The field picture as the first field of a frame, or a failed test.
fn first_field(outcome: FieldOutcome) -> Result<FirstField, VideoError> {
    match outcome {
        FieldOutcome::First(first) => Ok(first),
        FieldOutcome::Complete(_) => Err(wrong_outcome(
            "a first field decoded as FieldOutcome::Complete",
        )),
    }
}

/// The field picture as the second field, or a failed test.
fn complete(outcome: FieldOutcome) -> Result<Frame, VideoError> {
    match outcome {
        FieldOutcome::Complete(frame) => Ok(frame),
        FieldOutcome::First(_) => Err(wrong_outcome(
            "a second field decoded as FieldOutcome::First",
        )),
    }
}

/// u8 of a small field line or column count, which every rule below
/// keeps under 64.
fn small(value: usize) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

/// The I top field of a 16 by 64 interlaced frame, two macroblock rows of
/// the field, 6.3.3's (64 + 31) / 32 = 2.
///
/// Slice 1, field macroblock row 0. Increment '1', macroblock_type '1'
/// (Table B.2, Intra), no dct_type, which 6.2.5.1 codes only in a frame
/// picture. Block 0 dct_dc_size_luminance '101' (size 3), differential
/// '100' = 4, at or above half_range 4, so DC 128 + 4 = 132, End of Block
/// '10'. Block 1 '100' (size 0), 132. Block 2 '101', '010' = 2, below 4,
/// so (2 + 1) - 8 = -5 and DC 127. Block 3 size 0, 127. Cb '10' (size 2),
/// '11' = 3, at or above 2, DC 131. Cr '10', '01' = 1, below 2, so
/// (1 + 1) - 4 = -2 and DC 126. Slice 2, row 1: the predictors reset to
/// 128, 7.2.1, and every block codes size 0, so 128 throughout.
///
/// 7.4.1 and 7.5: a DC alone block of DC d reconstructs d at every sample.
/// 6.1.3: in a field picture each block takes successive lines of the
/// field by Figure 6-13, so blocks 0 and 1 are field lines 0 to 7 of the
/// macroblock and blocks 2 and 3 lines 8 to 15.
fn intra_top_field_picture() -> Vec<u8> {
    [
        i_field(TOP).as_slice(),
        &slice(
            1,
            "00001 0 1 1 101 100 10 100 10 101 010 10 100 10 10 11 10 10 01 10",
        ),
        &slice(2, &format!("00001 0 {DC_ONLY_MACROBLOCK}")),
        &SEQUENCE_END,
    ]
    .concat()
}

/// The top field values of `intra_top_field_picture`, field line l of the
/// 32: luminance 132 on lines 0 to 7, 127 on 8 to 15 and 128 from 16, and
/// chrominance field line l of the 16, blue 131 and red 126 on lines 0
/// to 7 and 128 from 8.
fn intra_top_luma(l: usize) -> u8 {
    match l {
        0..8 => 132,
        8..16 => 127,
        _ => 128,
    }
}

fn intra_top_cb(l: usize) -> u8 {
    if l < 8 { 131 } else { 128 }
}

fn intra_top_cr(l: usize) -> u8 {
    if l < 8 { 126 } else { 128 }
}

/// An I field pair, top then bottom, assembles one 16 by 64 frame,
/// 6.1.1.4.1. The top field is `intra_top_field_picture`.
///
/// The bottom field, slice 1. Block 0 '110' (size 4), '1001' = 9, at or
/// above 8, DC 137. Block 1 size 0, 137. Block 2 '01' (size 2), '00' = 0,
/// below 2, so (0 + 1) - 4 = -3 and DC 134. Block 3 size 0, 134. Cb '00'
/// (size 0), 128. Cr '110' (size 3), '111' = 7, at or above 4, DC 135.
/// Slice 2, every block size 0, 128.
///
/// Placement: field line l of the top field is frame row 2 l and of the
/// bottom field 2 l + 1, 6.1.1.3, and the same for the chrominance
/// field lines. So frame rows 0, 2 to 14 are 132, rows 16 to 30 are 127
/// and the even rows from 32 are 128, while rows 1 to 15 are 137, rows 17
/// to 31 are 134 and the odd rows from 33 are 128. The first field's
/// frame holds zero on the bottom lines until the second field fills
/// them. A decoder that wrote a field to the wrong parity, or wrote a
/// field picture's rows as frame rows, fails every line.
#[test]
fn an_intra_field_pair_assembles_one_frame() -> Result<(), VideoError> {
    let sequence = sequence(16, 64, false);
    let mut matrices = QuantMatrices::defaults();
    let top = intra_top_field_picture();
    assert_eq!(picture_structure(&top)?, PictureStructure::TopField);
    let first = first_field(decode_field_picture(
        &top,
        &sequence,
        &mut matrices,
        None,
        None,
        None,
    )?)?;
    assert_eq!(first.parity(), FieldParity::Top);
    assert_eq!(first.coding_type(), PictureCodingType::Intra);
    expect_fields(
        first.frame(),
        |_, p, l| match p {
            FieldParity::Top => intra_top_luma(l),
            FieldParity::Bottom => 0,
        },
        |_, p, l| match p {
            FieldParity::Top => intra_top_cb(l),
            FieldParity::Bottom => 0,
        },
        |_, p, l| match p {
            FieldParity::Top => intra_top_cr(l),
            FieldParity::Bottom => 0,
        },
    );
    let bottom: Vec<u8> = [
        i_field(BOTTOM).as_slice(),
        &slice(
            1,
            "00001 0 1 1 110 1001 10 100 10 01 00 10 100 10 00 10 110 111 10",
        ),
        &slice(2, &format!("00001 0 {DC_ONLY_MACROBLOCK}")),
        &SEQUENCE_END,
    ]
    .concat();
    assert_eq!(picture_structure(&bottom)?, PictureStructure::BottomField);
    let frame = complete(decode_field_picture(
        &bottom,
        &sequence,
        &mut matrices,
        Some(&first),
        None,
        None,
    )?)?;
    assert_eq!((frame.width, frame.height), (16, 64));
    expect_fields(
        &frame,
        |_, p, l| match (p, l) {
            (FieldParity::Top, _) => intra_top_luma(l),
            (FieldParity::Bottom, 0..8) => 137,
            (FieldParity::Bottom, 8..16) => 134,
            (FieldParity::Bottom, _) => 128,
        },
        |_, p, l| match (p, l) {
            (FieldParity::Top, _) => intra_top_cb(l),
            (FieldParity::Bottom, _) => 128,
        },
        |_, p, l| match (p, l) {
            (FieldParity::Top, _) => intra_top_cr(l),
            (FieldParity::Bottom, 0..8) => 135,
            (FieldParity::Bottom, _) => 128,
        },
    );
    Ok(())
}

/// The `width` by 64 reference of the field-based tests, column uniform with
/// two distinct fields. Luminance top field line l is 10 + 4 l and bottom
/// 140 + 2 l, l from 0 to 31. Blue chrominance top line l is 40 + 6 l and
/// bottom 200 - 4 l, red top 90 + 2 l and bottom 30 + 8 l, l from 0 to 15.
fn tall_reference(width: usize) -> Frame {
    field_frame(
        width,
        64,
        |_, p, l| match p {
            FieldParity::Top => 10 + 4 * small(l),
            FieldParity::Bottom => 140 + 2 * small(l),
        },
        |_, p, l| match p {
            FieldParity::Top => 40 + 6 * small(l),
            FieldParity::Bottom => 200 - 4 * small(l),
        },
        |_, p, l| match p {
            FieldParity::Top => 90 + 2 * small(l),
            FieldParity::Bottom => 30 + 8 * small(l),
        },
    )
}

/// Field-based prediction in a P field picture, Table 7-13's Field-based
/// row, the first field of its frame reading each field of the forward
/// reference, 7.6.2.1. The picture is a 16 by 64 top field and the
/// reference `tall_reference`.
///
/// Slice 1, field macroblock row 0: increment '1', macroblock_type '001'
/// (Table B.3, MC, Not Coded), field_motion_type '01' (Field-based, Table
/// 6-18, motion_vector_count 1, mv_format Field), then
/// motion_vertical_field_select[0][0] '1' (bottom), horizontal '1' = 0
/// and vertical '0010' = +2 under f_code 1. Slice 2, row 1: '1' '001'
/// '01', select '0' (top), '1' and vertical '0011' = -2.
///
/// 7.6.3.1 in a field picture: the vertical component is not halved, and
/// each slice resets the predictor to 0, so row 0's vector is (0, 2) and
/// row 1's (0, -2), in field lines.
///
/// Luminance, 7.6.4 from field line 16 mb_y of the selected field. Row 0
/// reads the bottom field one line down: 140 + 2(l + 1) = 142 + 2 l for
/// field lines l of 0 to 15. Row 1 reads the top field one line up from
/// line 16 + j: 10 + 4(15 + j) = 70 + 4 j.
///
/// Chrominance, 7.6.3.7 halves the vectors to (0, 1) and (0, -1), and
/// 7.6.7.2 sizes a field picture's prediction at 8 by 8 from chrominance
/// field line 8 mb_y. Row 0, the bottom field half a line down: blue
/// (200 - 4 l + 196 - 4 l) // 2 = 198 - 4 l and red (30 + 8 l + 38 + 8 l)
/// // 2 = 34 + 8 l. Row 1, int_vec -1 DIV 2 = -1 with the half sample,
/// lines 7 + j and 8 + j of the top field: blue (40 + 6(7 + j) + 40 +
/// 6(8 + j)) // 2 = 85 + 6 j and red (90 + 2(7 + j) + 90 + 2(8 + j)) // 2
/// = 105 + 2 j.
///
/// The samples land on the top field's frame rows, and the bottom lines
/// stay zero for the second field. A decoder that ignored the select
/// would read row 0 from the top field, 14 + 4 l, and one that placed a
/// field macroblock row at 8 mb_y would read row 1 from the wrong lines.
#[test]
fn a_p_field_reads_the_selected_field_of_its_reference() -> Result<(), VideoError> {
    let reference = tall_reference(16);
    let picture: Vec<u8> = [
        p_field(TOP).as_slice(),
        &slice(1, "00001 0 1 001 01 1 1 0010"),
        &slice(2, "00001 0 1 001 01 0 1 0011"),
        &SEQUENCE_END,
    ]
    .concat();
    let first = first_field(decode_field_picture(
        &picture,
        &sequence(16, 64, false),
        &mut QuantMatrices::defaults(),
        None,
        Some(&reference),
        None,
    )?)?;
    assert_eq!(first.parity(), FieldParity::Top);
    assert_eq!(first.coding_type(), PictureCodingType::Predictive);
    expect_fields(
        first.frame(),
        |_, p, l| match p {
            FieldParity::Top if l < 16 => 142 + 2 * small(l),
            FieldParity::Top => 70 + 4 * small(l - 16),
            FieldParity::Bottom => 0,
        },
        |_, p, l| match p {
            FieldParity::Top if l < 8 => 198 - 4 * small(l),
            FieldParity::Top => 85 + 6 * small(l - 8),
            FieldParity::Bottom => 0,
        },
        |_, p, l| match p {
            FieldParity::Top if l < 8 => 34 + 8 * small(l),
            FieldParity::Top => 105 + 2 * small(l - 8),
            FieldParity::Bottom => 0,
        },
    );
    Ok(())
}

/// A P second field predicts from its own frame's first field, 7.6.2.1:
/// the most recently decoded reference field of the other parity is the
/// first field of the same coded frame. The first field is the I top
/// field of `intra_top_field_picture`, so 6.3.10 allows a P second field
/// and 7.6.3.5 lets it predict from that I field alone.
///
/// The bottom field, slice 1: '1' '001' '01', select '0' (top), zero
/// vector '1' '1'. Slice 2: '1' '001' '01', select '0', '1' and vertical
/// '0011' = -2. The forward reference handed in is `tall_reference`,
/// whose top field differs everywhere from the first field.
///
/// Row 0 copies the first field's lines 0 to 15: luminance 132 on lines
/// 0 to 7 and 127 on 8 to 15, chrominance blue 131 and red 126. Row 1
/// reads one field line up from line 16 + j: line 15, 127, for j 0, and
/// 128 after. Its chrominance vector is (0, -1), lines 7 + j and 8 + j:
/// for j 0, blue (131 + 128) // 2 = 129.5, away from zero 130, and red
/// (126 + 128) // 2 = 127, and 128 after. The top lines keep the first
/// field. A decoder that read the previous frame instead of the first
/// field would give 10 + 4 l, and the same frame comes back without any
/// forward reference, since the I first field is all this field reads.
#[test]
fn a_p_second_field_predicts_from_its_own_first_field() -> Result<(), VideoError> {
    let sequence = sequence(16, 64, false);
    let mut matrices = QuantMatrices::defaults();
    let first = first_field(decode_field_picture(
        &intra_top_field_picture(),
        &sequence,
        &mut matrices,
        None,
        None,
        None,
    )?)?;
    let bottom: Vec<u8> = [
        p_field(BOTTOM).as_slice(),
        &slice(1, "00001 0 1 001 01 0 1 1"),
        &slice(2, "00001 0 1 001 01 0 1 0011"),
        &SEQUENCE_END,
    ]
    .concat();
    let reference = tall_reference(16);
    for forward in [Some(&reference), None] {
        let frame = complete(decode_field_picture(
            &bottom,
            &sequence,
            &mut matrices,
            Some(&first),
            forward,
            None,
        )?)?;
        expect_fields(
            &frame,
            |_, p, l| match (p, l) {
                (FieldParity::Top, _) => intra_top_luma(l),
                (FieldParity::Bottom, 0..8) => 132,
                (FieldParity::Bottom, 8..17) => 127,
                (FieldParity::Bottom, _) => 128,
            },
            |_, p, l| match (p, l) {
                (FieldParity::Top, _) => intra_top_cb(l),
                (FieldParity::Bottom, 0..8) => 131,
                (FieldParity::Bottom, 8) => 130,
                (FieldParity::Bottom, _) => 128,
            },
            |_, p, l| match (p, l) {
                (FieldParity::Top, _) => intra_top_cr(l),
                (FieldParity::Bottom, 0..8) => 126,
                (FieldParity::Bottom, 8) => 127,
                (FieldParity::Bottom, _) => 128,
            },
        );
    }
    Ok(())
}

/// The field reference of `field_reference` with `width` columns: column
/// uniform, luminance top field line l 10 + 4 l and bottom 151 + 2 l,
/// blue top 40 + 6 l and bottom 200 - 4 l, red top 90 + 2 l and bottom
/// 30 + 8 l.
fn wide_field_reference(width: usize) -> Frame {
    field_frame(
        width,
        32,
        |_, p, l| match p {
            FieldParity::Top => 10 + 4 * small(l),
            FieldParity::Bottom => 151 + 2 * small(l),
        },
        |_, p, l| match p {
            FieldParity::Top => 40 + 6 * small(l),
            FieldParity::Bottom => 200 - 4 * small(l),
        },
        |_, p, l| match p {
            FieldParity::Top => 90 + 2 * small(l),
            FieldParity::Bottom => 30 + 8 * small(l),
        },
    )
}

/// 16x8 MC in a P field picture, Table 7-13's 16 x 8 MC row and 7.6.7.3:
/// the upper 16 by 8 region and the lower one each predict with their own
/// vector from their own reference field.
///
/// A 16 by 32 top field, one macroblock, reference `field_reference`.
/// Increment '1', '001', field_motion_type '10' (16x8 MC, Table 6-18,
/// motion_vector_count 2, mv_format Field), then
/// motion_vertical_field_select[0][0] '1' (bottom) with '1' and '0010',
/// vector'[0][0] = (0, 2) against PMV[0][0], and
/// motion_vertical_field_select[1][0] '0' (top) with '1' and '0011',
/// vector'[1][0] = (0, -2) against PMV[1][0], both predictors 0 at the
/// slice start.
///
/// Upper, field lines j of 0 to 7, from the bottom field one line down:
/// 151 + 2(j + 1) = 153 + 2 j. Lower, field lines 8 + k, from the top
/// field one line up: 10 + 4(7 + k) = 38 + 4 k. 7.6.7.3 sizes each
/// chrominance region at 8 by 4 with 7.6.3.7's (0, 1) and (0, -1). Upper
/// lines j of 0 to 3, the bottom field half a line down: blue (200 - 4 j +
/// 196 - 4 j) // 2 = 198 - 4 j, red (30 + 8 j + 38 + 8 j) // 2 = 34 + 8 j.
/// Lower lines 4 + k, the top field lines 3 + k and 4 + k: blue (58 + 6 k +
/// 64 + 6 k) // 2 = 61 + 6 k, red (96 + 2 k + 98 + 2 k) // 2 = 97 + 2 k.
/// A decoder that used one vector for both regions would read past the
/// field or give 153 + 2 j or 38 + 4 k on the wrong half, and one that
/// decoded the lower vector against PMV[0] would give (0, 0) and 42 + 4 k.
#[test]
fn sixteen_by_eight_prediction_takes_a_vector_per_region() -> Result<(), VideoError> {
    let reference = field_reference();
    let picture: Vec<u8> = [
        p_field(TOP).as_slice(),
        &slice(1, "00001 0 1 001 10 1 1 0010 0 1 0011"),
        &SEQUENCE_END,
    ]
    .concat();
    let first = first_field(decode_field_picture(
        &picture,
        &sequence(16, 32, false),
        &mut QuantMatrices::defaults(),
        None,
        Some(&reference),
        None,
    )?)?;
    expect_fields(
        first.frame(),
        |_, p, l| match p {
            FieldParity::Top if l < 8 => 153 + 2 * small(l),
            FieldParity::Top => 38 + 4 * small(l - 8),
            FieldParity::Bottom => 0,
        },
        |_, p, l| match p {
            FieldParity::Top if l < 4 => 198 - 4 * small(l),
            FieldParity::Top => 61 + 6 * small(l - 4),
            FieldParity::Bottom => 0,
        },
        |_, p, l| match p {
            FieldParity::Top if l < 4 => 34 + 8 * small(l),
            FieldParity::Top => 97 + 2 * small(l - 4),
            FieldParity::Bottom => 0,
        },
    );
    Ok(())
}

/// The 32 by 32 reference of the dual-prime field test, varying by column
/// and by field line with even steps, so every half sample average is
/// exact. Luminance top field line l is 10 + 2 x + 2 l and bottom 150 + 2 x +
/// 2 l. Blue top 40 + 2 x + 2 l and bottom 140 + 2 x + 2 l. Red top
/// 220 - 2 x - 2 l and bottom 100 - 2 x + 2 l.
fn dual_prime_field_reference() -> Frame {
    field_frame(
        32,
        32,
        |x, p, l| match p {
            FieldParity::Top => 10 + 2 * small(x) + 2 * small(l),
            FieldParity::Bottom => 150 + 2 * small(x) + 2 * small(l),
        },
        |x, p, l| match p {
            FieldParity::Top => 40 + 2 * small(x) + 2 * small(l),
            FieldParity::Bottom => 140 + 2 * small(x) + 2 * small(l),
        },
        |x, p, l| match p {
            FieldParity::Top => 220 - 2 * small(x) - 2 * small(l),
            FieldParity::Bottom => 100 - 2 * small(x) + 2 * small(l),
        },
    )
}

/// The first field of the dual-prime test, its top field values: field
/// line l, column x, with macroblock 0's dual-prime averages left of 16
/// and macroblock 1's copy of the reference's top field right of it.
fn dual_prime_top_luma(x: usize, l: usize) -> u8 {
    if x < 16 {
        82 + 2 * small(x) + 2 * small(l)
    } else {
        10 + 2 * small(x) + 2 * small(l)
    }
}

fn dual_prime_top_cb(x: usize, l: usize) -> u8 {
    if x < 8 {
        91 + 2 * small(x) + 2 * small(l)
    } else {
        40 + 2 * small(x) + 2 * small(l)
    }
}

fn dual_prime_top_cr(x: usize, l: usize) -> u8 {
    if x < 8 {
        160 - 2 * small(x)
    } else {
        220 - 2 * small(x) - 2 * small(l)
    }
}

/// AC4a's field clause: dual prime in both field pictures of a P frame,
/// 7.6.3.6 and 7.6.3.7, the first field a P field as 7.6.3.5 requires.
/// The sequence is 32 by 32, two macroblocks per field row, and the
/// forward reference is `dual_prime_field_reference`.
///
/// The top field, slice 1. Macroblock 0: '1' '001', field_motion_type
/// '11' (Dual-Prime, Table 6-18, mv_format Field, dmv 1, no select), then
/// horizontal '0010' = +2, dmvector[0] '0' = 0 (Table B.11), vertical '1'
/// = 0 and dmvector[1] '10' = +1. Macroblock 1: '1' '001' '01', select '0'
/// (top), horizontal '0011' = -2 against PMV[0][0] = 2, vertical '1', so
/// the zero vector.
///
/// Macroblock 0's vectors. vector'[0][0] = (2, 0). Table 7-11 for
/// picture_structure 01: m[1][0] = 1, and Table 7-12: e[1][0] = -1, so
/// 7.6.3.6's vector'[2][0] = ((2 * 1) // 2 + 0, (0 * 1) // 2 - 1 + 1) =
/// (1, 0). Luminance, field line l, column x of 0 to 15: the same parity
/// prediction reads the top field one sample right, 10 + 2(x + 1) + 2 l =
/// 12 + 2 x + 2 l, and the opposite parity one reads the bottom field half
/// a sample right, (150 + 2 x + 2 l + 152 + 2 x + 2 l) // 2 = 151 + 2 x +
/// 2 l. 7.6.7.4 averages them: (163 + 4 x + 4 l) // 2 = 81.5 + 2 x + 2 l,
/// away from zero 82 + 2 x + 2 l. Chrominance, 7.6.3.7 after 7.6.3.6:
/// chroma(vector'[0][0]) = (1, 0) and chroma(vector'[2][0]) = (1 / 2, 0)
/// = (0, 0). Blue same (40 + 2 x + 2 l + 42 + 2 x + 2 l) // 2 = 41 + 2 x +
/// 2 l, opposite 140 + 2 x + 2 l, average (181 + 4 x + 4 l) // 2, away
/// from zero 91 + 2 x + 2 l. Red same 219 - 2 x - 2 l, opposite 100 - 2 x +
/// 2 l, average (319 - 4 x) // 2 = 159.5 - 2 x, away from zero 160 - 2 x.
/// Macroblock 1 copies the top field.
///
/// The bottom field, second of the frame, slice 1. Macroblock 0: '1'
/// '001' '11', '0010' = +2, dmvector[0] '11' = -1, '1' = 0, dmvector[1]
/// '11' = -1. Macroblock 1: '1' '001' '01', select '1' (bottom), '0011'
/// and '1', the zero vector. Table 7-11 for picture_structure 10: m[0][1]
/// = 1, Table 7-12: e[0][1] = +1, so vector'[2][0] = ((2 * 1) // 2 - 1,
/// 0 + 1 - 1) = (0, 0). 7.6.2.1: the same parity, bottom, field is the
/// reference frame's, and the opposite parity, top, field is the most
/// recently decoded one, this frame's own first field. Luminance, x of 0
/// to 15: same 150 + 2(x + 1) + 2 l = 152 + 2 x + 2 l, opposite the first
/// field's 82 + 2 x + 2 l, average (234 + 4 x + 4 l) // 2 = 117 + 2 x +
/// 2 l. Chrominance: same chroma (1, 0) on the bottom field, blue 141 +
/// 2 x + 2 l and red 99 - 2 x + 2 l, and opposite chroma (0, 0) on the
/// first field, blue 91 + 2 x + 2 l and red 160 - 2 x. Averages: blue
/// (232 + 4 x + 4 l) // 2 = 116 + 2 x + 2 l, red (259 - 4 x + 2 l) // 2,
/// away from zero 130 - 2 x + l. Macroblock 1 copies the bottom field.
///
/// Wrong implementations each fail: m 3 for the field structure gives a
/// top field opposite vector of (3, 0) and 83 + 2 x + 2 l, e of the other
/// sign reads past the field, and a second field reading the previous
/// frame's top field gives 81 + 2 x + 2 l. Chroma scaled before the
/// derivation gives the top field ((1 * 1) // 2 + 0, 0) = (1, 0) for the
/// opposite chroma vector, half a sample right on the bottom field. Blue
/// does not see it: (140 + 2 x + 2 l + 142 + 2 x + 2 l) // 2 = 141 + 2 x +
/// 2 l, and (41 + 2 x + 2 l + 141 + 2 x + 2 l) // 2 = 91 + 2 x + 2 l, the
/// same as the right order. Red does: the opposite prediction becomes
/// (100 - 2 x + 2 l + 98 - 2 x + 2 l) // 2 = 99 - 2 x + 2 l, and the
/// average (219 - 2 x - 2 l + 99 - 2 x + 2 l) // 2 = 159 - 2 x against the
/// right 160 - 2 x.
#[test]
fn field_picture_dual_prime_predicts_both_fields_of_a_p_frame() -> Result<(), VideoError> {
    let reference = dual_prime_field_reference();
    let sequence = sequence(32, 32, false);
    let mut matrices = QuantMatrices::defaults();
    let top: Vec<u8> = [
        p_field(TOP).as_slice(),
        &slice(1, "00001 0 1 001 11 0010 0 1 10 1 001 01 0 0011 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let first = first_field(decode_field_picture(
        &top,
        &sequence,
        &mut matrices,
        None,
        Some(&reference),
        None,
    )?)?;
    expect_fields(
        first.frame(),
        |x, p, l| match p {
            FieldParity::Top => dual_prime_top_luma(x, l),
            FieldParity::Bottom => 0,
        },
        |x, p, l| match p {
            FieldParity::Top => dual_prime_top_cb(x, l),
            FieldParity::Bottom => 0,
        },
        |x, p, l| match p {
            FieldParity::Top => dual_prime_top_cr(x, l),
            FieldParity::Bottom => 0,
        },
    );
    let bottom: Vec<u8> = [
        p_field(BOTTOM).as_slice(),
        &slice(1, "00001 0 1 001 11 0010 11 1 11 1 001 01 1 0011 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = complete(decode_field_picture(
        &bottom,
        &sequence,
        &mut matrices,
        Some(&first),
        Some(&reference),
        None,
    )?)?;
    expect_fields(
        &frame,
        |x, p, l| match p {
            FieldParity::Top => dual_prime_top_luma(x, l),
            FieldParity::Bottom if x < 16 => 117 + 2 * small(x) + 2 * small(l),
            FieldParity::Bottom => 150 + 2 * small(x) + 2 * small(l),
        },
        |x, p, l| match p {
            FieldParity::Top => dual_prime_top_cb(x, l),
            FieldParity::Bottom if x < 8 => 116 + 2 * small(x) + 2 * small(l),
            FieldParity::Bottom => 140 + 2 * small(x) + 2 * small(l),
        },
        |x, p, l| match p {
            FieldParity::Top => dual_prime_top_cr(x, l),
            FieldParity::Bottom if x < 8 => 130 - 2 * small(x) + small(l),
            FieldParity::Bottom => 100 - 2 * small(x) + 2 * small(l),
        },
    );
    Ok(())
}

/// Dual prime in the second macroblock row of a field picture reads both
/// reference fields from field line 16 mb_y and chrominance field line
/// 8 mb_y, 7.6.4 with 7.6.7.4's 8 by 8 chrominance. A 16 by 64 P top
/// field, reference `tall_reference(16)`.
///
/// Slice 1, row 0: '1' '001' '01', select '0', '1' '1', a copy of the top
/// field, luminance 10 + 4 l, blue 40 + 6 l and red 90 + 2 l. Slice 2,
/// row 1: '1' '001' '11', horizontal '1' = 0, dmvector[0] '0', vertical
/// '1' = 0, dmvector[1] '10' = +1. Tables 7-11 and 7-12 for the top field,
/// m[1][0] = 1 and e[1][0] = -1, give vector'[2][0] = (0, 0 - 1 + 1) =
/// (0, 0), so both predictions are whole samples of field line l from 16
/// to 31: luminance (10 + 4 l + 140 + 2 l) // 2 = 75 + 3 l. Chrominance
/// field lines l from 8 to 15: blue (40 + 6 l + 200 - 4 l) // 2 = 120 + l
/// and red (90 + 2 l + 30 + 8 l) // 2 = 60 + 5 l. A decoder that placed
/// the dual-prime chrominance at field line 4 mb_y would average lines 4
/// to 11 instead.
#[test]
fn field_dual_prime_reads_its_own_macroblock_row() -> Result<(), VideoError> {
    let reference = tall_reference(16);
    let picture: Vec<u8> = [
        p_field(TOP).as_slice(),
        &slice(1, "00001 0 1 001 01 0 1 1"),
        &slice(2, "00001 0 1 001 11 1 0 1 10"),
        &SEQUENCE_END,
    ]
    .concat();
    let first = first_field(decode_field_picture(
        &picture,
        &sequence(16, 64, false),
        &mut QuantMatrices::defaults(),
        None,
        Some(&reference),
        None,
    )?)?;
    expect_fields(
        first.frame(),
        |_, p, l| match p {
            FieldParity::Top if l < 16 => 10 + 4 * small(l),
            FieldParity::Top => 75 + 3 * small(l),
            FieldParity::Bottom => 0,
        },
        |_, p, l| match p {
            FieldParity::Top if l < 8 => 40 + 6 * small(l),
            FieldParity::Top => 120 + small(l),
            FieldParity::Bottom => 0,
        },
        |_, p, l| match p {
            FieldParity::Top if l < 8 => 90 + 2 * small(l),
            FieldParity::Top => 60 + 5 * small(l),
            FieldParity::Bottom => 0,
        },
    );
    Ok(())
}

/// The backward reference of the B field tests, `width` by 32 with
/// uniform fields: luminance top 50 and bottom 90, blue top 20 and bottom
/// 60, red top 220 and bottom 180.
fn uniform_fields(width: usize) -> Frame {
    field_frame(
        width,
        32,
        |_, p, _| match p {
            FieldParity::Top => 50,
            FieldParity::Bottom => 90,
        },
        |_, p, _| match p {
            FieldParity::Top => 20,
            FieldParity::Bottom => 60,
        },
        |_, p, _| match p {
            FieldParity::Top => 220,
            FieldParity::Bottom => 180,
        },
    )
}

/// A B field pair, both fields bidirectional and Field-based, 7.6.2.1's
/// fields of the two most recently reconstructed reference frames and
/// 7.6.7.2's average. Forward is `field_reference`, backward
/// `uniform_fields(16)`, 16 by 32.
///
/// The top field: '1', macroblock_type '10' (Table B.4, Interp, Not
/// Coded), '01', then motion_vectors(0), select '1' (bottom) with the
/// zero vector '1' '1', and motion_vectors(1), select '0' (top) with '1'
/// '1'. Luminance (151 + 2 l + 50) // 2 = 100.5 + l, away from zero
/// 101 + l. Blue (200 - 4 l + 20) // 2 = 110 - 2 l, red (30 + 8 l + 220)
/// // 2 = 125 + 4 l.
///
/// The bottom field, the second: forward select '0' (top) and backward
/// select '1' (bottom), zero vectors. Luminance (10 + 4 l + 90) // 2 = 50 +
/// 2 l, blue (40 + 6 l + 60) // 2 = 50 + 3 l, red (90 + 2 l + 180) // 2
/// = 135 + l. A B second field is no reference picture and never reads
/// its own first field: one that took the first field as its top forward
/// field would give (101 + l + 90) // 2.
#[test]
fn a_b_field_pair_averages_both_directions() -> Result<(), VideoError> {
    let forward = field_reference();
    let backward = uniform_fields(16);
    let sequence = sequence(16, 32, false);
    let mut matrices = QuantMatrices::defaults();
    let top: Vec<u8> = [
        b_field(TOP).as_slice(),
        &slice(1, "00001 0 1 10 01 1 1 1 0 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let first = first_field(decode_field_picture(
        &top,
        &sequence,
        &mut matrices,
        None,
        Some(&forward),
        Some(&backward),
    )?)?;
    assert_eq!(first.coding_type(), PictureCodingType::Bidirectional);
    let bottom: Vec<u8> = [
        b_field(BOTTOM).as_slice(),
        &slice(1, "00001 0 1 10 01 0 1 1 1 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = complete(decode_field_picture(
        &bottom,
        &sequence,
        &mut matrices,
        Some(&first),
        Some(&forward),
        Some(&backward),
    )?)?;
    expect_fields(
        &frame,
        |_, p, l| match p {
            FieldParity::Top => 101 + small(l),
            FieldParity::Bottom => 50 + 2 * small(l),
        },
        |_, p, l| match p {
            FieldParity::Top => 110 - 2 * small(l),
            FieldParity::Bottom => 50 + 3 * small(l),
        },
        |_, p, l| match p {
            FieldParity::Top => 125 + 4 * small(l),
            FieldParity::Bottom => 135 + small(l),
        },
    );
    Ok(())
}

/// A skipped macroblock in a P field picture, 7.6.6.1: Field-based from
/// the field of the same parity as the field being predicted, with the
/// zero vector. A 48 by 32 top field, reference `wide_field_reference(48)`.
///
/// Slice 1: macroblock 0, '1' '001' '01', select '1' (bottom), '1' '1'.
/// Macroblock 2, increment '011' = 2 (Table B.1), so macroblock 1 is
/// skipped, then '001' '01', select '1', '1' '1'. Macroblocks 0 and 2
/// copy the bottom field: luminance 151 + 2 l, blue 200 - 4 l, red 30 +
/// 8 l. The skipped macroblock 1, columns 16 to 31, copies the top field:
/// 10 + 4 l, blue 40 + 6 l, red 90 + 2 l. A decoder that predicted the
/// skipped macroblock from the opposite field would give the bottom
/// field's values there.
#[test]
fn a_skipped_p_field_macroblock_copies_the_same_parity_field() -> Result<(), VideoError> {
    let reference = wide_field_reference(48);
    let picture: Vec<u8> = [
        p_field(TOP).as_slice(),
        &slice(1, "00001 0 1 001 01 1 1 1 011 001 01 1 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let first = first_field(decode_field_picture(
        &picture,
        &sequence(48, 32, false),
        &mut QuantMatrices::defaults(),
        None,
        Some(&reference),
        None,
    )?)?;
    let skipped = |x: usize| (16..32).contains(&x);
    expect_fields(
        first.frame(),
        |x, p, l| match p {
            FieldParity::Top if skipped(x) => 10 + 4 * small(l),
            FieldParity::Top => 151 + 2 * small(l),
            FieldParity::Bottom => 0,
        },
        |x, p, l| match p {
            FieldParity::Top if skipped(2 * x) => 40 + 6 * small(l),
            FieldParity::Top => 200 - 4 * small(l),
            FieldParity::Bottom => 0,
        },
        |x, p, l| match p {
            FieldParity::Top if skipped(2 * x) => 90 + 2 * small(l),
            FieldParity::Top => 30 + 8 * small(l),
            FieldParity::Bottom => 0,
        },
    );
    Ok(())
}

/// A skipped macroblock in a B field picture, 7.6.6.3: Field-based from
/// the field of the same parity, in the previous macroblock's direction,
/// with the vector its predictor holds. A 48 by 64 bottom field, the
/// first of its frame, two field macroblock rows, forward
/// `tall_reference(48)` and backward `uniform_fields`'s values on 64
/// lines.
///
/// Slice 1, row 0: macroblock 0, '1', macroblock_type '0010' (Table B.4,
/// Fwd, Not Coded), '01', select '0' (top), horizontal '1' and vertical
/// '0010' = +2, so vector'[0][0] = (0, 2) and PMV[0][0] = (0, 2), which
/// 7.6.3.1 leaves unscaled in a field picture. Macroblock 2, increment
/// '011', '0010' '01', select '0', '1' and '1', the same (0, 2). Slice 2,
/// row 1: three macroblocks '1' '0010' '01' '0' '1' '1', the zero vector
/// from the slice start.
///
/// Row 0, field lines l of 0 to 15. Macroblocks 0 and 2 read the forward
/// top field one line down: 10 + 4(l + 1) = 14 + 4 l, and chrominance
/// half a line down, 7.6.3.7's (0, 1): blue (40 + 6 l + 46 + 6 l) // 2 =
/// 43 + 6 l, red (90 + 2 l + 92 + 2 l) // 2 = 91 + 2 l. The skipped
/// macroblock 1 predicts forward, as macroblock 0 did, with PMV[0][0] =
/// (0, 2), from the forward bottom field, its own parity: 140 + 2(l + 1) =
/// 142 + 2 l, blue (200 - 4 l + 196 - 4 l) // 2 = 198 - 4 l and red (30 +
/// 8 l + 38 + 8 l) // 2 = 34 + 8 l. Row 1 copies the forward top field: 10 +
/// 4 l, blue 40 + 6 l, red 90 + 2 l.
///
/// A decoder that kept macroblock 0's select would give the top field in
/// the skipped macroblock, one that predicted backward would give 90, 60
/// and 180, and one that kept the predictor doubled as in a frame picture
/// would read two lines down, 144 + 2 l.
#[test]
fn a_skipped_b_field_macroblock_copies_the_same_parity_field() -> Result<(), VideoError> {
    let forward = tall_reference(48);
    let backward = field_frame(
        48,
        64,
        |_, p, _| match p {
            FieldParity::Top => 50,
            FieldParity::Bottom => 90,
        },
        |_, p, _| match p {
            FieldParity::Top => 20,
            FieldParity::Bottom => 60,
        },
        |_, p, _| match p {
            FieldParity::Top => 220,
            FieldParity::Bottom => 180,
        },
    );
    let picture: Vec<u8> = [
        b_field(BOTTOM).as_slice(),
        &slice(1, "00001 0 1 0010 01 0 1 0010 011 0010 01 0 1 1"),
        &slice(2, "00001 0 1 0010 01 0 1 1 1 0010 01 0 1 1 1 0010 01 0 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let first = first_field(decode_field_picture(
        &picture,
        &sequence(48, 64, false),
        &mut QuantMatrices::defaults(),
        None,
        Some(&forward),
        Some(&backward),
    )?)?;
    assert_eq!(first.parity(), FieldParity::Bottom);
    let skipped = |x: usize| (16..32).contains(&x);
    expect_fields(
        first.frame(),
        |x, p, l| match p {
            FieldParity::Bottom if l >= 16 => 10 + 4 * small(l),
            FieldParity::Bottom if skipped(x) => 142 + 2 * small(l),
            FieldParity::Bottom => 14 + 4 * small(l),
            FieldParity::Top => 0,
        },
        |x, p, l| match p {
            FieldParity::Bottom if l >= 8 => 40 + 6 * small(l),
            FieldParity::Bottom if skipped(2 * x) => 198 - 4 * small(l),
            FieldParity::Bottom => 43 + 6 * small(l),
            FieldParity::Top => 0,
        },
        |x, p, l| match p {
            FieldParity::Bottom if l >= 8 => 90 + 2 * small(l),
            FieldParity::Bottom if skipped(2 * x) => 34 + 8 * small(l),
            FieldParity::Bottom => 91 + 2 * small(l),
            FieldParity::Top => 0,
        },
    );
    Ok(())
}

/// A concealment vector in a field picture, 6.2.5 and Table 7-13's intra
/// row: field_motion_type is absent and Field-based is assumed, so the
/// vector carries its motion_vertical_field_select, and 7.6.3.9 forms no
/// prediction from it.
///
/// A 16 by 32 I top field with concealment_motion_vectors 1 and forward
/// f_codes 1, 6.3.10. Increment '1', '1' (Intra), select '1', horizontal
/// '1' and vertical '1', marker_bit '1', then six DC alone blocks of size
/// 0 at the predictor: 128 throughout the top field. A decoder that read
/// no select would take the select bit as the horizontal code and the
/// marker bit as the vertical one, so the first block's code would start
/// one bit early and the blocks would decode to other values.
#[test]
fn a_field_concealment_vector_carries_its_field_select() -> Result<(), VideoError> {
    let picture: Vec<u8> = [
        PICTURE_HEADER.as_slice(),
        &field_extension([[1, 1], [15, 15]], TOP, true),
        &slice(
            1,
            "00001 0 1 1 1 1 1 1 100 10 100 10 100 10 100 10 00 10 00 10",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let first = first_field(decode_field_picture(
        &picture,
        &sequence(16, 32, false),
        &mut QuantMatrices::defaults(),
        None,
        None,
        None,
    )?)?;
    expect_fields(
        first.frame(),
        |_, p, _| match p {
            FieldParity::Top => 128,
            FieldParity::Bottom => 0,
        },
        |_, p, _| match p {
            FieldParity::Top => 128,
            FieldParity::Bottom => 0,
        },
        |_, p, _| match p {
            FieldParity::Top => 128,
            FieldParity::Bottom => 0,
        },
    );
    Ok(())
}

/// 16x8 MC in both directions of a B field picture, 7.6.7.3 with Table
/// 7-13's bidirectional 16 x 8 row: four vectors per macroblock in the
/// order vector'[0][0], vector'[1][0], vector'[0][1], vector'[1][1], each
/// with its own select and its own predictor PMV[r][s], and the four
/// region predictions averaged by direction. A 32 by 32 top field, the
/// first of its frame. Forward is `wide_field_reference(32)`. Backward
/// is column uniform: luminance top field line l 60 + 2 l and bottom 200 -
/// 2 l, blue top 100 + 2 l and bottom 20 + 4 l, red top 150 - 2 l and
/// bottom 70 + 6 l.
///
/// Macroblock 0: '1', macroblock_type '10' (Table B.4, Interp, Not
/// Coded), field_motion_type '10' (16x8 MC). Forward: select '1' with
/// '1' '0010', so (0, 2), and select '0' with '1' '0011', so (0, -2).
/// Backward: select '0' with '1' '010', so (0, 1), and select '1' with
/// '1' '011', so (0, -1). Each decodes against its own predictor, 0 at the
/// slice start, and leaves PMV[0][0] = (0, 2), PMV[1][0] = (0, -2),
/// PMV[0][1] = (0, 1) and PMV[1][1] = (0, -1). Table 7-10 updates no
/// other predictor after 16x8 MC.
///
/// Macroblock 1: '1' '10' '10'. Forward: select '0' with '1' '0011', 2 -
/// 2 = 0, so (0, 0), and select '1' with '1' '010', -2 + 1, so (0, -1).
/// Backward: select '1' with '1' '1', 1 + 0, so (0, 1), and select '0'
/// with '1' '1', PMV[1][1] + 0, so (0, -1).
///
/// Luminance, upper lines j of 0 to 7 and lower lines 8 + k, k of 0 to
/// 7. Macroblock 0, upper: forward bottom one line down 151 + 2(j + 1) =
/// 153 + 2 j, backward top half a line down (60 + 2 j + 62 + 2 j) // 2 =
/// 61 + 2 j, average (214 + 4 j) // 2 = 107 + 2 j. Lower: forward top one
/// line up 10 + 4(7 + k) = 38 + 4 k, backward bottom half a line up from
/// line 8 + k, lines 7 + k and 8 + k, (200 - 2(7 + k) + 200 - 2(8 + k))
/// // 2 = 185 - 2 k, average (223 + 2 k) // 2 = 111.5 + k, away from zero
/// 112 + k. Macroblock 1, upper: forward top 10 + 4 j, backward bottom
/// half a line down (200 - 2 j + 198 - 2 j) // 2 = 199 - 2 j, average
/// (209 + 2 j) // 2, away from zero 105 + j. Lower: forward bottom half a
/// line up (151 + 2(7 + k) + 151 + 2(8 + k)) // 2 = 166 + 2 k, backward top
/// half a line up (60 + 2(7 + k) + 60 + 2(8 + k)) // 2 = 75 + 2 k, average
/// (241 + 4 k) // 2, away from zero 121 + 2 k.
///
/// Chrominance, 7.6.3.7 truncates each vector to half: macroblock 0's
/// forward (0, 1) and (0, -1) and backward (0, 0) and (0, 0), macroblock
/// 1's all (0, 0). 8 by 4 per region, upper lines j of 0 to 3 and lower
/// lines 4 + k. Macroblock 0, upper: forward bottom half down, blue (200 -
/// 4 j + 196 - 4 j) // 2 = 198 - 4 j and red (30 + 8 j + 38 + 8 j) // 2 =
/// 34 + 8 j, backward top, blue 100 + 2 j and red 150 - 2 j, averages
/// blue (298 - 2 j) // 2 = 149 - j and red (184 + 6 j) // 2 = 92 + 3 j.
/// Lower: forward top half up, lines 3 + k and 4 + k, blue (58 + 6 k + 64 +
/// 6 k) // 2 = 61 + 6 k and red (96 + 2 k + 98 + 2 k) // 2 = 97 + 2 k,
/// backward bottom line 4 + k, blue 36 + 4 k and red 94 + 6 k, averages
/// blue (97 + 10 k) // 2, away from zero 49 + 5 k, and red (191 + 8 k) //
/// 2, away from zero 96 + 4 k. Macroblock 1, upper: forward top, blue 40 +
/// 6 j and red 90 + 2 j, backward bottom, blue 20 + 4 j and red 70 + 6 j,
/// averages 30 + 5 j and 80 + 4 j. Lower: forward bottom line 4 + k, blue
/// 184 - 4 k and red 62 + 8 k, backward top line 4 + k, blue 108 + 2 k
/// and red 142 - 2 k, averages (292 - 2 k) // 2 = 146 - k and (204 + 6 k)
/// // 2 = 102 + 3 k.
///
/// A decoder that decoded the lower backward vector against PMV[0][1]
/// would give macroblock 0's lower backward vector 1 - 1 = 0 and a
/// luminance of (38 + 4 k + 184 - 2 k) // 2 = 111 + k. One that swapped
/// the backward regions would read the backward bottom field above its
/// first line.
#[test]
fn b_field_sixteen_by_eight_keeps_four_vectors_and_their_predictors() -> Result<(), VideoError> {
    let forward = wide_field_reference(32);
    let backward = field_frame(
        32,
        32,
        |_, p, l| match p {
            FieldParity::Top => 60 + 2 * small(l),
            FieldParity::Bottom => 200 - 2 * small(l),
        },
        |_, p, l| match p {
            FieldParity::Top => 100 + 2 * small(l),
            FieldParity::Bottom => 20 + 4 * small(l),
        },
        |_, p, l| match p {
            FieldParity::Top => 150 - 2 * small(l),
            FieldParity::Bottom => 70 + 6 * small(l),
        },
    );
    let picture: Vec<u8> = [
        b_field(TOP).as_slice(),
        &slice(
            1,
            "00001 0 \
             1 10 10 1 1 0010 0 1 0011 0 1 010 1 1 011 \
             1 10 10 0 1 0011 1 1 010 1 1 1 0 1 1",
        ),
        &SEQUENCE_END,
    ]
    .concat();
    let first = first_field(decode_field_picture(
        &picture,
        &sequence(32, 32, false),
        &mut QuantMatrices::defaults(),
        None,
        Some(&forward),
        Some(&backward),
    )?)?;
    expect_fields(
        first.frame(),
        |x, p, l| match (p, x < 16, l < 8) {
            (FieldParity::Bottom, _, _) => 0,
            (FieldParity::Top, true, true) => 107 + 2 * small(l),
            (FieldParity::Top, true, false) => 112 + small(l - 8),
            (FieldParity::Top, false, true) => 105 + small(l),
            (FieldParity::Top, false, false) => 121 + 2 * small(l - 8),
        },
        |x, p, l| match (p, x < 8, l < 4) {
            (FieldParity::Bottom, _, _) => 0,
            (FieldParity::Top, true, true) => 149 - small(l),
            (FieldParity::Top, true, false) => 49 + 5 * small(l - 4),
            (FieldParity::Top, false, true) => 30 + 5 * small(l),
            (FieldParity::Top, false, false) => 146 - small(l - 4),
        },
        |x, p, l| match (p, x < 8, l < 4) {
            (FieldParity::Bottom, _, _) => 0,
            (FieldParity::Top, true, true) => 92 + 3 * small(l),
            (FieldParity::Top, true, false) => 96 + 4 * small(l - 4),
            (FieldParity::Top, false, true) => 80 + 4 * small(l),
            (FieldParity::Top, false, false) => 102 + 3 * small(l - 4),
        },
    );
    Ok(())
}

/// A P frame coded bottom field first, 6.1.1.4.1, whose second field is
/// the top field. 7.6.2.1: the top field's most recently decoded
/// reference field of the bottom parity is the frame's own first field,
/// not the forward reference's bottom field. A 16 by 32 frame, forward
/// `field_reference`.
///
/// The bottom field: '1' '001' '01', select '0' (top), '1' '1', so its
/// lines copy the forward top field, luminance 10 + 4 l, blue 40 + 6 l and
/// red 90 + 2 l, which differ from the forward bottom field's 151 + 2 l,
/// 200 - 4 l and 30 + 8 l. The top field: '1' '001' '01', select '1'
/// (bottom), '1' '1', so it copies the first field's bottom lines: 10 +
/// 4 l, 40 + 6 l and 90 + 2 l on the top lines too. A decoder that read
/// the forward reference's bottom field for a top second field would give
/// 151 + 2 l, 200 - 4 l and 30 + 8 l there.
#[test]
fn a_top_second_field_predicts_from_its_bottom_first_field() -> Result<(), VideoError> {
    let forward = field_reference();
    let sequence = sequence(16, 32, false);
    let mut matrices = QuantMatrices::defaults();
    let bottom: Vec<u8> = [
        p_field(BOTTOM).as_slice(),
        &slice(1, "00001 0 1 001 01 0 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let first = first_field(decode_field_picture(
        &bottom,
        &sequence,
        &mut matrices,
        None,
        Some(&forward),
        None,
    )?)?;
    assert_eq!(first.parity(), FieldParity::Bottom);
    let top: Vec<u8> = [
        p_field(TOP).as_slice(),
        &slice(1, "00001 0 1 001 01 1 1 1"),
        &SEQUENCE_END,
    ]
    .concat();
    let frame = complete(decode_field_picture(
        &top,
        &sequence,
        &mut matrices,
        Some(&first),
        Some(&forward),
        None,
    )?)?;
    expect_fields(
        &frame,
        |_, _, l| 10 + 4 * small(l),
        |_, _, l| 40 + 6 * small(l),
        |_, _, l| 90 + 2 * small(l),
    );
    Ok(())
}

/// Coded residuals in a P field picture, 7.6.8, added to the prediction
/// on the field's lines. A 32 by 32 top field, forward
/// `wide_field_reference(32)`, slice quantiser_scale_code '10000' = 16.
///
/// Macroblock 0: '1', macroblock_type '01' (Table B.3, No MC, Coded), so
/// no field_motion_type, and 7.6.3.5 predicts Field-based from the field
/// of the same parity, the top, with the zero vector. coded_block_pattern
/// '1010' = 32 (Table B.9), block 0 alone, whose bits are '1' '0' (the
/// first coefficient's '1s' form, run 0 level +1) and End of Block '10'.
/// Macroblock 1: '1', '1' (MC, Coded), '01' (Field-based), select '1'
/// (bottom), '1' '1', the zero vector, coded_block_pattern '1101' = 4,
/// block 3 alone, '1' '0' '10'.
///
/// 7.4.2.3 with the default non-intra weight 16 and quantiser_scale 32,
/// Table 7-6's linear column for code 16: F[0][0] = (2 * 1 + 1) * 16 * 32
/// / 32 = 48. The sum is even, so 7.4.4 raises F[7][7] to 1, which moves
/// no rounding. 7.5: the IDCT is 48 / 8 = 6 at every sample.
///
/// 6.1.3 with Figure 6-13: in a field picture block 0 is field lines 0 to
/// 7, columns 0 to 7 of the macroblock, and block 3 field lines 8 to 15,
/// columns 8 to 15. So macroblock 0's top lines are 10 + 4 l plus 6, 16 +
/// 4 l, in columns 0 to 7 of lines 0 to 7, and 10 + 4 l elsewhere.
/// Macroblock 1's are 151 + 2 l plus 6, 157 + 2 l, in columns 24 to 31 of
/// lines 8 to 15, and 151 + 2 l elsewhere. The chrominance blocks are
/// uncoded: blue 40 + 6 l and red 90 + 2 l in macroblock 0, 200 - 4 l and
/// 30 + 8 l in macroblock 1. A decoder that predicted the No MC
/// macroblock from the opposite field would give 151 + 2 l there, and one
/// that dropped the residual of a predicted field macroblock would lose
/// the 6.
#[test]
fn p_field_residuals_land_on_the_fields_lines() -> Result<(), VideoError> {
    let forward = wide_field_reference(32);
    let picture: Vec<u8> = [
        p_field(TOP).as_slice(),
        &slice(1, "10000 0 1 01 1010 1 0 10 1 1 01 1 1 1 1101 1 0 10"),
        &SEQUENCE_END,
    ]
    .concat();
    let first = first_field(decode_field_picture(
        &picture,
        &sequence(32, 32, false),
        &mut QuantMatrices::defaults(),
        None,
        Some(&forward),
        None,
    )?)?;
    expect_fields(
        first.frame(),
        |x, p, l| match p {
            FieldParity::Bottom => 0,
            FieldParity::Top if x < 8 && l < 8 => 16 + 4 * small(l),
            FieldParity::Top if x < 16 => 10 + 4 * small(l),
            FieldParity::Top if x >= 24 && l >= 8 => 157 + 2 * small(l),
            FieldParity::Top => 151 + 2 * small(l),
        },
        |x, p, l| match p {
            FieldParity::Bottom => 0,
            FieldParity::Top if x < 8 => 40 + 6 * small(l),
            FieldParity::Top => 200 - 4 * small(l),
        },
        |x, p, l| match p {
            FieldParity::Bottom => 0,
            FieldParity::Top if x < 8 => 90 + 2 * small(l),
            FieldParity::Top => 30 + 8 * small(l),
        },
    );
    Ok(())
}
