//! The picture layer of the MPEG-2 video decoder, Rec. ITU-T H.262
//! (02/2000) 6.2.3 to 6.2.6 with the reconstruction of 7.6: the picture
//! header, the picture coding extension, the quant matrix extension, the
//! slice and macroblock loops, and the decoded samples of INTRA FRAME,
//! P FRAME and B FRAME pictures: frame-based and field-based prediction
//! in either direction, the bidirectional average of 7.6.7, the skipped
//! macroblocks of 7.6.6 and dual prime in P frame pictures, and the I, P
//! and B field pictures of picture_structure 01 and 10, with field-based,
//! 16 by 8 and dual-prime prediction.
//!
//! # Field pictures
//!
//! A field picture codes one field of a frame, 6.1.1.3, and 6.1.1.4.1
//! pairs two field pictures of opposite parity into one coded frame. 7.6.2.1 lets
//! the second field predict from the first, so the first field's samples
//! must reach the second field's decode. The API keeps
//! [`decode_picture`] for frame pictures, unchanged, and adds
//! [`decode_field_picture`], which takes the frame's first field as an
//! optional [`FirstField`] beside the same `forward` and `backward`
//! reference frames:
//!
//! - With no first field the picture is a first field. Its samples are
//!   written to the lines of its parity in a new frame, and it comes back
//!   as [`FieldOutcome::First`], a [`FirstField`] that records the frame,
//!   the parity and the picture_coding_type.
//! - With a first field the picture is the second field. The first
//!   field's frame is copied, the second field's samples are written to
//!   the lines of the other parity, and the whole frame comes back as
//!   [`FieldOutcome::Complete`].
//!
//! The first field is borrowed and copied, never consumed, so a refused
//! second field leaves the caller's first field and references as they
//! were, as every refusal of this module does. The copy is one frame of
//! samples per coded frame. The caller learns the structure before it
//! chooses an entry point through [`picture_structure`], and each entry
//! point refuses the other's structure by name. This is the smallest
//! change the session needs: it keeps one [`FirstField`] between the two
//! field pictures of a frame, and treats the completed frame exactly as a
//! decoded frame picture.
//!
//! In a field picture the macroblock rows cover the field, 6.3.3's
//! (vertical_size + 31) / 32, and macroblock row r holds field lines
//! 16 r to 16 r + 15, which are frame lines 2 l for the top field and
//! 2 l + 1 for the bottom. dct_type is absent, 6.2.5.1, so every block is
//! frame organised within the field, 6.1.3. The reference fields are
//! 7.6.2.1's: a P first field reads both fields of `forward`, and a P
//! second field reads the field of its own parity from `forward` and the
//! field of the other parity from its own first field. A B field reads
//! the fields of `forward` and `backward`, 7.6.2.1's two most recently
//! reconstructed reference frames, and never its own first field, which
//! is no reference.
//!
//! Every clause cited in this module is from the 02/2000 edition
//! transcribed in `docs/lld/codecs.md`'s F-242 section, as in the sibling
//! modules. Every read is checked, so a stream that ends inside a syntax
//! element is a [`VideoError::Truncated`] and a stream that contradicts a
//! clause is a [`VideoError::Malformed`] whose reason names it. No input
//! panics.

use super::idct::idct;
use super::motion::{
    ChromaFormat, Component, FieldParity, MotionVector, MvFormat, PictureStructure, Plane,
    chroma_vector, combine_predictions, dual_prime_opposite_vector, dual_prime_prediction,
    predict_block, reconstruct_vector,
};
use super::quant::{
    DEFAULT_INTRA_WEIGHTS, DEFAULT_NON_INTRA_WEIGHTS, intra_dc_mult, inverse_quantise,
    quantiser_scale,
};
use super::vlc::{
    DcPredictors, MacroblockAddress, PictureCodingType, START_CODE_PREFIX, Vlc, ZIGZAG_SCAN,
    decode_block, decode_coded_block_pattern, decode_dmvector, decode_macroblock_address_increment,
    decode_macroblock_type, decode_motion_code,
};
use crate::video::VideoError;

/// The structure name every refusal of this module carries, matching the
/// sibling modules of this decoder.
const STRUCTURE: &str = "MPEG-2 video";

/// Why a parse of this module refused the stream: every refusal carries
/// the structure name and a reason sentence that names the clause.
fn refusal(reason: &'static str) -> VideoError {
    VideoError::Malformed {
        structure: STRUCTURE,
        reason,
    }
}

/// A stream whose bytes run out inside a syntax element or before a
/// structure the syntax requires.
fn truncated() -> VideoError {
    VideoError::Truncated {
        structure: STRUCTURE,
    }
}

/// One decoded picture, 6.1.3's 4:2:0 macroblock structure: a luminance
/// plane and the two chrominance planes, each sized to whole macroblocks,
/// so a picture of 15 by 15 samples still carries 16 by 16.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The luminance width in samples, a whole number of macroblocks.
    pub width: usize,
    /// The luminance height in samples, a whole number of macroblocks.
    pub height: usize,
    /// The luminance plane, `width` times `height` samples in raster order.
    pub y: Vec<u8>,
    /// The blue chrominance plane, `width / 2` by `height / 2`.
    pub cb: Vec<u8>,
    /// The red chrominance plane, `width / 2` by `height / 2`.
    pub cr: Vec<u8>,
}

impl Frame {
    /// A zeroed frame of `mb_width` by `mb_height` macroblocks.
    fn new(mb_width: usize, mb_height: usize) -> Result<Self, VideoError> {
        let width = mb_width
            .checked_mul(16)
            .ok_or_else(|| refusal("a frame wider than this build addresses"))?;
        let height = mb_height
            .checked_mul(16)
            .ok_or_else(|| refusal("a frame taller than this build addresses"))?;
        let chroma_width = mb_width
            .checked_mul(8)
            .ok_or_else(|| refusal("a frame wider than this build addresses"))?;
        let chroma_height = mb_height
            .checked_mul(8)
            .ok_or_else(|| refusal("a frame taller than this build addresses"))?;
        let y_len = width
            .checked_mul(height)
            .ok_or_else(|| refusal("a frame larger than this build allocates"))?;
        let chroma_len = chroma_width
            .checked_mul(chroma_height)
            .ok_or_else(|| refusal("a frame larger than this build allocates"))?;
        Ok(Self {
            width,
            height,
            y: vec![0; y_len],
            cb: vec![0; chroma_len],
            cr: vec![0; chroma_len],
        })
    }

    /// The chrominance width, 6.1.3's 4:2:0 halving. Macroblock alignment
    /// makes the division exact.
    pub fn chroma_width(&self) -> usize {
        self.width / 2
    }

    /// The chrominance height, 6.1.3's 4:2:0 halving. Macroblock alignment
    /// makes the division exact.
    pub fn chroma_height(&self) -> usize {
        self.height / 2
    }
}

/// The first field picture of a coded frame once it has decoded, which the
/// frame's second field picture completes, 6.1.1.4.1. The frame holds the
/// first field's samples on the lines of its parity and zero on the
/// others. The session keeps it between the two field pictures and hands
/// it to [`decode_field_picture`] with the second.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstField {
    frame: Frame,
    parity: FieldParity,
    coding_type: PictureCodingType,
}

impl FirstField {
    /// The frame, the first field's lines decoded and the other parity's
    /// still zero.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// The first field's parity, Table 6-14's picture_structure.
    pub fn parity(&self) -> FieldParity {
        self.parity
    }

    /// The first field's picture_coding_type, which 6.1.1.4.1 lets the
    /// second field's follow.
    pub fn coding_type(&self) -> PictureCodingType {
        self.coding_type
    }
}

/// What [`decode_field_picture`] returns: the first field of a coded
/// frame, awaiting its second, or the frame the second field completes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldOutcome {
    /// A first field, decoded with no [`FirstField`] given.
    First(FirstField),
    /// The whole frame, both fields decoded, from a second field.
    Complete(Frame),
}

/// The level identification of Table 8-3 this slice admits, the four
/// levels whose f_code bounds Table 8-8 gives. The session reads it from
/// profile_and_level_indication and hands it to every picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Table 8-3's 1010.
    Low,
    /// Table 8-3's 1000.
    Main,
    /// Table 8-3's 0110.
    High1440,
    /// Table 8-3's 0100.
    High,
}

/// The sequence level parameters a picture needs, which the session hands
/// each picture. The quantiser matrices are not among them, because a
/// picture's quant matrix extension changes them for every later picture,
/// so they are the caller held [`QuantMatrices`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SequenceParams {
    /// The 14 bit horizontal size of 6.3.3, never zero.
    pub horizontal_size: u32,
    /// The 14 bit vertical size of 6.3.3, never zero.
    pub vertical_size: u32,
    /// 6.3.6's chroma_format. This slice reads 4:2:0 alone.
    pub chroma_format: ChromaFormat,
    /// progressive_sequence of the sequence extension, which 6.3.3's
    /// macroblock height formula reads.
    pub progressive: bool,
    /// Whether a sequence_scalable_extension is present. This slice reads
    /// no scalable mode.
    pub scalable: bool,
    /// The level of Table 8-3, whose f_code bounds Table 8-8 gives.
    pub level: Level,
}

/// The four quantiser matrices of 6.3.11 in force, in the raster order
/// `W[v][u]` that 7.4 reads, row v then column u.
///
/// This is decoder state that outlives a picture. 6.3.11: when a
/// sequence_header_code is decoded every matrix resets to its default, a
/// download in a sequence header or a quant matrix extension replaces the
/// previous values, and a load flag of 0 means no change. So the session
/// builds one with [`QuantMatrices::from_sequence_header`] at each sequence
/// header and passes it to every [`decode_picture`] until the next, which
/// updates it when a picture's quant matrix extension downloads a matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantMatrices {
    intra: [i32; 64],
    non_intra: [i32; 64],
    chroma_intra: [i32; 64],
    chroma_non_intra: [i32; 64],
}

impl Default for QuantMatrices {
    fn default() -> Self {
        Self::defaults()
    }
}

impl QuantMatrices {
    /// The default matrices of 6.3.11: the default intra matrix for both
    /// intra matrices and all 16 for both non intra matrices.
    pub fn defaults() -> Self {
        Self {
            intra: DEFAULT_INTRA_WEIGHTS,
            non_intra: DEFAULT_NON_INTRA_WEIGHTS,
            chroma_intra: DEFAULT_INTRA_WEIGHTS,
            chroma_non_intra: DEFAULT_NON_INTRA_WEIGHTS,
        }
    }

    /// The matrices after a sequence header, 6.2.2.1 with 6.3.11. Every
    /// matrix resets to its default, then each downloaded matrix replaces
    /// both its luminance and its chrominance matrix. `intra` and
    /// `non_intra` are the 64 bytes of intra_quantiser_matrix and
    /// non_intra_quantiser_matrix as the bitstream carries them, in the
    /// zigzag order of 7.3.1, or None when the load flag is 0.
    ///
    /// A zero entry, which 6.3.11 forbids, and an intra matrix whose first
    /// entry is not 8, which 6.3.11 reserves, are refused by name.
    pub fn from_sequence_header(
        intra: Option<&[u8; 64]>,
        non_intra: Option<&[u8; 64]>,
    ) -> Result<Self, VideoError> {
        let mut matrices = Self::defaults();
        if let Some(download) = intra {
            matrices.load_intra(&matrix_from_download(download, true)?);
        }
        if let Some(download) = non_intra {
            matrices.load_non_intra(&matrix_from_download(download, false)?);
        }
        Ok(matrices)
    }

    /// The intra matrix in force, raster order.
    pub fn intra(&self) -> &[i32; 64] {
        &self.intra
    }

    /// The non intra matrix in force, raster order.
    pub fn non_intra(&self) -> &[i32; 64] {
        &self.non_intra
    }

    /// The chroma intra matrix in force, raster order, which only 4:2:2
    /// and 4:4:4 read.
    pub fn chroma_intra(&self) -> &[i32; 64] {
        &self.chroma_intra
    }

    /// The chroma non intra matrix in force, raster order, which only
    /// 4:2:2 and 4:4:4 read.
    pub fn chroma_non_intra(&self) -> &[i32; 64] {
        &self.chroma_non_intra
    }

    /// 6.3.11's intra_quantiser_matrix: the new values replace the intra
    /// matrix, and with 4:2:2 and 4:4:4 the chroma intra matrix as well.
    /// 4:2:0 never reads the chroma matrix, so copying it in every format
    /// keeps one rule without changing any 4:2:0 sample.
    fn load_intra(&mut self, matrix: &[i32; 64]) {
        self.intra = *matrix;
        self.chroma_intra = *matrix;
    }

    /// 6.3.11's non_intra_quantiser_matrix, the same rule for the two non
    /// intra matrices.
    fn load_non_intra(&mut self, matrix: &[i32; 64]) {
        self.non_intra = *matrix;
        self.chroma_non_intra = *matrix;
    }
}

/// One downloaded matrix of 6.3.11 in raster order. `download` holds the 64
/// entries as the bitstream carries them, W'[n] of 7.3.1, and 7.3.1 maps
/// them through the zigzag scan alone, scan[0], whatever alternate_scan
/// says: W[v][u] = W'[scan[0][v][u]].
///
/// 6.3.11 forbids a zero entry in every matrix, and reserves every first
/// entry but 8 in an intra matrix, so both are refused by name.
fn matrix_from_download(download: &[u8; 64], intra: bool) -> Result<[i32; 64], VideoError> {
    if download.contains(&0) {
        return Err(refusal(
            "a quantiser matrix entry of zero, which 6.3.11 forbids",
        ));
    }
    if intra && download.first() != Some(&8) {
        return Err(refusal(
            "an intra quantiser matrix whose first entry is not 8, which 6.3.11 reserves",
        ));
    }
    let mut matrix = [0i32; 64];
    for (slot, &scan_position) in matrix.iter_mut().zip(ZIGZAG_SCAN.iter()) {
        // ZIGZAG_SCAN is indexed by raster position v * 8 + u and holds
        // scan[0][v][u], every value below 64.
        let entry = download
            .get(scan_position)
            .copied()
            .ok_or_else(|| refusal("a scan position outside the 64 of 7.3"))?;
        *slot = i32::from(entry);
    }
    Ok(matrix)
}

/// What a picture carries once its headers are parsed. The four matrices
/// start at the caller's [`QuantMatrices`] and a quant matrix extension
/// replaces any of them, 6.2.3.2. They go back to the caller only when the
/// picture decodes.
struct PictureParams {
    /// f_code[s][t] of 6.2.3.1, s 0 forward and 1 backward, t 0 horizontal
    /// and 1 vertical, each 1 to 9 or 15.
    f_code: [[u32; 2]; 2],
    /// intra_dc_precision, Table 6-13: 0 to 3 for 8 to 11 bits.
    intra_dc_precision: u32,
    /// top_field_first, which Table 7-11 reads for a frame picture's
    /// dual-prime field distances.
    top_field_first: bool,
    /// frame_pred_frame_dct, which decides whether dct_type is coded.
    frame_pred_frame_dct: bool,
    /// concealment_motion_vectors, which puts a motion vector in every
    /// intra macroblock.
    concealment_motion_vectors: bool,
    /// q_scale_type, Table 7-6's column select.
    q_scale_type: bool,
    /// intra_vlc_format, Table B.14 against Table B.15.
    intra_vlc_format: bool,
    /// alternate_scan, 7.3's scan select.
    alternate_scan: bool,
    /// picture_structure, Table 6-14: a frame picture or one field.
    structure: PictureStructure,
    /// The effective intra quantiser matrix.
    intra_matrix: [i32; 64],
    /// The effective non intra quantiser matrix, which non intra blocks
    /// read.
    non_intra_matrix: [i32; 64],
    /// The effective chroma intra matrix, used by 4:2:2 and 4:4:4, which
    /// this slice refuses.
    #[allow(dead_code)]
    chroma_intra_matrix: [i32; 64],
    /// The effective chroma non intra matrix, used by 4:2:2 and 4:4:4,
    /// which this slice refuses.
    #[allow(dead_code)]
    chroma_non_intra_matrix: [i32; 64],
}

/// Decodes one frame picture of clause 6.2 and clause 7.6, an I, a P or
/// a B picture, and returns its samples.
///
/// `picture` holds the bytes from the picture start code to the next
/// start code that opens a following unit, which may be included or cut
/// off, or to the end of the stream. `sequence` carries the sequence
/// level parameters. `matrices` are the quantiser matrices in force, which
/// a quant matrix extension in this picture updates for every later
/// picture, 6.3.11, and which are left unchanged on any refusal.
/// `forward` and `backward` are the reference frames of 7.6.2. A P
/// picture predicts from `forward`, 7.6.2.2's most recently
/// reconstructed reference frame, and ignores `backward`. A B picture
/// predicts from the two most recently reconstructed reference frames:
/// `backward` is the more recent, which every B picture needs, and
/// `forward` the one before it, which is read only by a macroblock that
/// predicts forward, so a B picture with no earlier reference, as at the
/// start of a closed group of pictures, decodes as long as it predicts
/// backward alone. An I picture reads neither.
///
/// A field picture is refused by name, because [`decode_field_picture`]
/// decodes it. A scalable sequence and a chroma format above 4:2:0 are
/// refused by name as later slices' work, and a stream that contradicts a
/// clause is refused with the clause's reason.
/// The Main profile's restricted slice structure, 6.1.2.2 with Table 8-5,
/// requires every macroblock in a slice, so a picture whose slices leave
/// one uncovered is refused, as Truncated when the bytes ran out and as
/// Malformed when a following start code ended the picture. On any
/// refusal nothing is written to the references or to `matrices`.
///
/// After a refusal `matrices` no longer reflects the stream, because the
/// refused picture may carry a quant matrix extension that was never
/// read, or was read and then discarded. Before the next picture decodes,
/// the caller either applies the refused picture's quant matrix
/// extension downloads read from its headers, as the session does for a
/// refused B-frame, or resets the matrices at the next sequence header,
/// 6.3.11, as the session does after a refused I-frame or P-frame.
/// Otherwise a later picture is quietly dequantised with stale weights.
pub fn decode_picture(
    picture: &[u8],
    sequence: &SequenceParams,
    matrices: &mut QuantMatrices,
    forward: Option<&Frame>,
    backward: Option<&Frame>,
) -> Result<Frame, VideoError> {
    let (frame, _, _) = decode(
        picture,
        sequence,
        matrices,
        Entry::Frame { forward, backward },
    )?;
    Ok(frame)
}

/// Decodes one field picture of clause 6.2 and clause 7.6, picture_structure
/// 01 or 10, an I, a P or a B field, into the frame of its coded frame.
///
/// `picture`, `sequence` and `matrices` are as [`decode_picture`] reads
/// them, and so is every refusal, which leaves `matrices`, `first` and the
/// references unchanged. `first` is None for the first field picture of a
/// coded frame, which returns [`FieldOutcome::First`], and the decoded
/// first field for the second, which returns [`FieldOutcome::Complete`],
/// 6.1.1.4.1. `forward` and `backward` are the reference frames of 7.6.2,
/// the same two the session holds for a frame picture.
///
/// The reference fields are 7.6.2.1's. A P field predicts from the most
/// recently decoded reference field of each parity: for a first field
/// both are fields of `forward`, and for a second field the field of the
/// other parity is the first field of the same frame and the field of its
/// own parity is still `forward`'s. A P field picture without the
/// reference it reads is refused by name. A B field predicts from the
/// fields of `forward` and `backward`, the two most recently reconstructed
/// reference frames, as a B frame picture does, and needs `backward`.
///
/// 6.1.1.4.1 and 6.3.10 bind the pair: a second field of the first's
/// parity is refused by name, and so is a second field whose
/// picture_coding_type differs from the first's, except a P second field
/// after an I first field. Such a P field may predict from the I field
/// alone, 7.6.3.5, so its same parity prediction, dual prime, a
/// macroblock with neither motion nor intra and a skipped macroblock are
/// each refused by name.
///
/// A frame picture is refused by name, because [`decode_picture`] decodes
/// it.
pub fn decode_field_picture(
    picture: &[u8],
    sequence: &SequenceParams,
    matrices: &mut QuantMatrices,
    first: Option<&FirstField>,
    forward: Option<&Frame>,
    backward: Option<&Frame>,
) -> Result<FieldOutcome, VideoError> {
    let (frame, parity, coding_type) = decode(
        picture,
        sequence,
        matrices,
        Entry::Field {
            first,
            forward,
            backward,
        },
    )?;
    // decode refuses a frame picture through this entry point, so the
    // parity is always present here, and nothing after decode refuses:
    // the matrices it updated stay consistent with the returned picture.
    Ok(match (first, parity) {
        (None, Some(parity)) => FieldOutcome::First(FirstField {
            frame,
            parity,
            coding_type,
        }),
        _ => FieldOutcome::Complete(frame),
    })
}

/// picture_structure of the picture coding extension, Table 6-14, read
/// from the picture header and its coding extension alone, so the session
/// can choose [`decode_picture`] or [`decode_field_picture`]. A picture
/// whose header or coding extension is refused there is refused here with
/// the same reason.
pub fn picture_structure(picture: &[u8]) -> Result<PictureStructure, VideoError> {
    match start_codes(picture).first() {
        Some(&0) if picture.get(3) == Some(&0x00) => {}
        _ => {
            return Err(refusal(
                "a picture that does not open with a picture start code",
            ));
        }
    }
    let mut params = PictureParams::new(&QuantMatrices::defaults());
    let (position, _) = parse_picture_header(picture)?;
    parse_picture_coding_extension(picture, position, &mut params)?;
    Ok(params.structure)
}

/// Applies the quant matrix extensions of a picture's headers to
/// `matrices` without decoding its slices, 6.3.11: a download replaces the
/// matrix for every later picture until the next sequence header, whether
/// or not the picture's own samples decode. The session uses it for a B
/// picture it refuses or does not decode, which no picture predicts from,
/// so the pictures after it still dequantise with the weights the stream
/// downloaded. The picture header, coding extension and every extension
/// before the first slice are read as [`decode_picture`] reads them, and a
/// refusal there leaves `matrices` unchanged.
pub fn apply_quant_matrix_extensions(
    picture: &[u8],
    sequence: &SequenceParams,
    matrices: &mut QuantMatrices,
) -> Result<(), VideoError> {
    match start_codes(picture).first() {
        Some(&0) if picture.get(3) == Some(&0x00) => {}
        _ => {
            return Err(refusal(
                "a picture that does not open with a picture start code",
            ));
        }
    }
    let mut params = PictureParams::new(matrices);
    let (position, _) = parse_picture_header(picture)?;
    let position = parse_picture_coding_extension(picture, position, &mut params)?;
    parse_extensions_and_user_data(picture, position, sequence, &mut params)?;
    *matrices = QuantMatrices {
        intra: params.intra_matrix,
        non_intra: params.non_intra_matrix,
        chroma_intra: params.chroma_intra_matrix,
        chroma_non_intra: params.chroma_non_intra_matrix,
    };
    Ok(())
}

/// picture_coding_type of the picture header, Table 6-12, read from the
/// header alone, so the session tells the reference pictures it keeps
/// from the B pictures it does not before any picture decodes. A header
/// refused there is refused here with the same reason.
pub fn picture_coding_type(picture: &[u8]) -> Result<PictureCodingType, VideoError> {
    match start_codes(picture).first() {
        Some(&0) if picture.get(3) == Some(&0x00) => {}
        _ => {
            return Err(refusal(
                "a picture that does not open with a picture start code",
            ));
        }
    }
    let (_, coding_type) = parse_picture_header(picture)?;
    Ok(coding_type)
}

/// The entry point a picture arrived through, with the reference pictures
/// it was handed.
#[derive(Clone, Copy)]
enum Entry<'a> {
    /// [`decode_picture`]: a frame picture and its two reference frames.
    Frame {
        forward: Option<&'a Frame>,
        backward: Option<&'a Frame>,
    },
    /// [`decode_field_picture`]: a field picture, the first field of its
    /// frame when it is the second, and the two reference frames.
    Field {
        first: Option<&'a FirstField>,
        forward: Option<&'a Frame>,
        backward: Option<&'a Frame>,
    },
}

impl PictureParams {
    /// The parameters before the picture's headers are read: the matrices
    /// in force, every flag zero and the structure a frame.
    fn new(matrices: &QuantMatrices) -> Self {
        Self {
            f_code: [[0; 2]; 2],
            intra_dc_precision: 0,
            top_field_first: false,
            frame_pred_frame_dct: false,
            concealment_motion_vectors: false,
            q_scale_type: false,
            intra_vlc_format: false,
            alternate_scan: false,
            structure: PictureStructure::Frame,
            intra_matrix: matrices.intra,
            non_intra_matrix: matrices.non_intra,
            chroma_intra_matrix: matrices.chroma_intra,
            chroma_non_intra_matrix: matrices.chroma_non_intra,
        }
    }
}

/// The decode both entry points share, returning the frame with the
/// field parity of a field picture, None for a frame picture, and the
/// coding type.
fn decode(
    picture: &[u8],
    sequence: &SequenceParams,
    matrices: &mut QuantMatrices,
    entry: Entry<'_>,
) -> Result<(Frame, Option<FieldParity>, PictureCodingType), VideoError> {
    check_sequence(sequence)?;
    let mb_width = mb_width_of(sequence)?;
    let mb_height = mb_height_of(sequence)?;

    let codes = start_codes(picture);
    match codes.first() {
        Some(&0) if picture.get(3) == Some(&0x00) => {}
        _ => {
            return Err(refusal(
                "a picture that does not open with a picture start code",
            ));
        }
    }
    let mut params = PictureParams::new(matrices);
    // 6.3.9's next_start_code() after each header: the next unit opens at
    // the next byte boundary, so each parser returns that position.
    let (mut position, coding_type) = parse_picture_header(picture)?;
    position = parse_picture_coding_extension(picture, position, &mut params)?;
    let structure = params.structure;
    let parity = match (entry, structure) {
        (Entry::Frame { .. }, PictureStructure::Frame) => None,
        (Entry::Frame { .. }, _) => {
            return Err(refusal(
                "a field picture, which decode_field_picture decodes",
            ));
        }
        (Entry::Field { .. }, PictureStructure::Frame) => {
            return Err(refusal("a frame picture, which decode_picture decodes"));
        }
        (Entry::Field { .. }, PictureStructure::TopField) => Some(FieldParity::Top),
        (Entry::Field { .. }, PictureStructure::BottomField) => Some(FieldParity::Bottom),
    };
    if parity.is_some() {
        // 6.3.5: a progressive sequence "contains only progressive
        // frame-pictures".
        if sequence.progressive {
            return Err(refusal(
                "a field picture in a progressive sequence, which 6.3.5 forbids",
            ));
        }
        // 6.3.10: frame_pred_frame_dct "In a field picture it shall be
        // '0'", and it decides the macroblock syntax.
        if params.frame_pred_frame_dct {
            return Err(refusal(
                "a frame_pred_frame_dct of one in a field picture, which 6.3.10 forbids",
            ));
        }
    }
    // 6.3.10's f_code rules: an I picture keeps both f_codes at 15
    // without concealment motion vectors, and a P picture uses its
    // forward f_codes while keeping its backward f_codes at 15. 6.3.10
    // sets no rule for a B picture, which may code vectors in both
    // directions, and Table 7-8 keeps 15 for an f_code "not used", so a
    // B picture that predicts in one direction alone may carry 15 in the
    // other. A vector that arrives under an f_code of 15 is refused where
    // it is read, in any picture.
    match coding_type {
        PictureCodingType::Intra => check_intra_f_codes(&params)?,
        PictureCodingType::Predictive => {
            if params.f_code.get(1) != Some(&[15, 15]) {
                return Err(refusal(
                    "a backward f_code other than 15 in a P picture, which 6.3.10 forbids",
                ));
            }
        }
        PictureCodingType::Bidirectional => {}
    }
    // Table 8-8, printed p. 112: the f_code bounds follow the level of
    // Table 8-3 the session reads from profile_and_level_indication and
    // hands every picture. The Low level bounds the horizontal f_codes at
    // 7 and the vertical f_codes at 4 in a frame picture and 3 in a field
    // picture, the Main level at 8, 5 and 4, and the High-1440 and High
    // levels at 9, 5 and 4. 15 is "not used", 6.3.10, and a vector that
    // arrives under it is refused where it is read, and 10 to 14 are
    // refused where an f_code is read, so only a value at most 9 is
    // measured against a bound here.
    let (horizontal_bound, vertical_frame_bound) = match sequence.level {
        Level::Low => (7, 4),
        Level::Main => (8, 5),
        Level::High1440 | Level::High => (9, 5),
    };
    let vertical_bound = if parity.is_some() {
        match sequence.level {
            Level::Low => 3,
            Level::Main | Level::High1440 | Level::High => 4,
        }
    } else {
        vertical_frame_bound
    };
    for &[horizontal, vertical] in &params.f_code {
        if horizontal > horizontal_bound && horizontal <= 9 {
            // The High-1440 and High bounds are 9 themselves, the top of
            // the range this check measures, so no f_code in 1 to 9 lies
            // above them and this arm is unreachable: 10 to 14 are
            // refused where an f_code is read, 6.3.10, and 15 where a
            // vector is read, in any picture. It stays a named refusal so
            // that an unreachable arm fails closed instead of skipping
            // the vertical check below.
            return Err(match sequence.level {
                Level::Low => {
                    refusal("a horizontal f_code above 7 at the Low level, which Table 8-8 forbids")
                }
                Level::Main => refusal(
                    "a horizontal f_code above 8 at the Main level, which Table 8-8 forbids",
                ),
                Level::High1440 => refusal(
                    "a horizontal f_code above 9 at the High-1440 level, which Table 8-8 forbids",
                ),
                Level::High => refusal(
                    "a horizontal f_code above 9 at the High level, which Table 8-8 forbids",
                ),
            });
        }
        if vertical > vertical_bound && vertical <= 9 {
            return Err(match (sequence.level, parity.is_some()) {
                (Level::Low, false) => refusal(
                    "a vertical f_code above 4 in a frame picture at the Low level, which Table 8-8 forbids",
                ),
                (Level::Low, true) => refusal(
                    "a vertical f_code above 3 in a field picture at the Low level, which Table 8-8 forbids",
                ),
                (Level::Main, false) => refusal(
                    "a vertical f_code above 5 in a frame picture at the Main level, which Table 8-8 forbids",
                ),
                (Level::Main, true) => refusal(
                    "a vertical f_code above 4 in a field picture at the Main level, which Table 8-8 forbids",
                ),
                (Level::High1440, false) => refusal(
                    "a vertical f_code above 5 in a frame picture at the High-1440 level, which Table 8-8 forbids",
                ),
                (Level::High1440, true) => refusal(
                    "a vertical f_code above 4 in a field picture at the High-1440 level, which Table 8-8 forbids",
                ),
                (Level::High, false) => refusal(
                    "a vertical f_code above 5 in a frame picture at the High level, which Table 8-8 forbids",
                ),
                (Level::High, true) => refusal(
                    "a vertical f_code above 4 in a field picture at the High level, which Table 8-8 forbids",
                ),
            });
        }
    }
    let (layout, mut frame) = match (entry, parity) {
        (Entry::Frame { forward, backward }, _) => (
            Layout::Frame(picture_references(
                coding_type,
                forward,
                backward,
                mb_width,
                mb_height,
            )?),
            Frame::new(mb_width, mb_height)?,
        ),
        (
            Entry::Field {
                first,
                forward,
                backward,
            },
            Some(parity),
        ) => {
            let layout = field_layout(
                coding_type,
                parity,
                first,
                forward,
                backward,
                mb_width,
                mb_height,
            )?;
            // 6.1.1.4.1: the second field completes the first field's
            // frame, so it writes its lines into a copy of that frame and
            // the caller's first field is untouched on a refusal.
            let frame = match first {
                Some(first) => first.frame.clone(),
                None => Frame::new(mb_width, mb_height)?,
            };
            (Layout::Field(layout), frame)
        }
        (Entry::Field { .. }, None) => {
            return Err(refusal("a frame picture, which decode_picture decodes"));
        }
    };
    // 6.3.3: a field picture's macroblock rows cover the field,
    // (vertical_size + 31) / 32, half the interlaced frame's mb_height.
    let mb_rows = if parity.is_some() {
        mb_height / 2
    } else {
        mb_height
    };
    let mb_count = mb_width
        .checked_mul(mb_rows)
        .ok_or_else(|| refusal("a frame larger than this build allocates"))?;
    position = parse_extensions_and_user_data(picture, position, sequence, &mut params)?;
    // 6.3.10: frame_pred_frame_dct shall be 1 in a progressive sequence.
    if sequence.progressive && !params.frame_pred_frame_dct {
        return Err(refusal(
            "a frame_pred_frame_dct of zero in a progressive sequence, which shall be one",
        ));
    }

    // 6.2.3.7's picture_data is do { slice() } while a slice start code
    // follows, so the first code after the extensions and user data is a
    // slice. The extension parser leaves `position` on a whole start code.
    match picture.get(position + 3).copied() {
        Some(0x01..=0xAF) => {}
        Some(_) => {
            return Err(refusal(
                "a picture with no slice, which 6.2.3.7's picture_data forbids",
            ));
        }
        None => return Err(truncated()),
    }
    // The slices, 6.2.4. Every remaining start code is a slice until the
    // first code of a following unit.
    let mut slices = codes
        .iter()
        .copied()
        .skip_while(|&code_position| code_position < position)
        .peekable();
    // 6.1.2: slices come in raster order and never overlap, and 6.1.2.2
    // encloses every macroblock in one. `covered` is the first macroblock
    // address no slice has decoded yet, and `previous_first` the first
    // address of the slice before.
    let mut covered = 0usize;
    let mut previous_first: Option<usize> = None;
    // Whether a start code of a following unit ended the picture, rather
    // than the end of its bytes.
    let mut ended_at_code = false;
    while let Some(code_position) = slices.next() {
        let code = match picture.get(code_position + 3).copied() {
            Some(code) => code,
            None => return Err(truncated()),
        };
        match code {
            // 6.2.2's grammar after picture_data() allows only the next
            // picture or group of pictures header, a sequence header or the
            // sequence end, and 6.2.1's sequence error code marks a stream
            // error. Each ends this picture here.
            0x00 | 0xB3 | 0xB4 | 0xB7 | 0xB8 => {
                ended_at_code = true;
                break;
            }
            0xB5 => {
                return Err(refusal(
                    "an extension start code inside the picture's slices",
                ));
            }
            // 6.2.2 places user data only after a sequence extension, a
            // group of pictures header or a picture coding extension,
            // never after picture_data().
            0xB2 => {
                return Err(refusal(
                    "user data after the picture's slices, which 6.2.2's grammar does not allow",
                ));
            }
            0xB0 | 0xB1 | 0xB6 | 0xB9..=0xFF => {
                return Err(refusal("a reserved start code inside the picture's slices"));
            }
            // slice_start_code, 6.2.4: the last byte is
            // slice_vertical_position, 01 through AF, 6.3.16.
            0x01..=0xAF => {
                // 6.3.16: the macroblock row of the picture, which in a
                // field picture counts the field's rows.
                let row = usize::from(u16::from(code) - 1);
                if row >= mb_rows {
                    return Err(refusal(
                        "a slice_vertical_position whose macroblock row lies outside the picture",
                    ));
                }
                // The slice's coded extent runs to the next start code.
                // The window keeps that prefix, because 6.2.4's loop
                // condition reads its 23 zero bits as the end of the
                // macroblock data.
                let window_end = slices.peek().map_or(picture.len(), |&next| next + 3);
                let window = picture
                    .get(code_position + 4..window_end)
                    .ok_or_else(|| refusal("a slice whose coded extent is empty"))?;
                let (first, end) = decode_slice(
                    window,
                    &params,
                    coding_type,
                    layout,
                    mb_width,
                    row,
                    &mut frame,
                )
                .map_err(|error| cut_by_start_code(error, "a slice cut short before its end"))?;
                if previous_first.is_some_and(|previous| first < previous) {
                    return Err(refusal(
                        "a slice that starts before the previous slice, against 6.1.2's raster order",
                    ));
                }
                if first < covered {
                    return Err(refusal(
                        "a slice that overlaps the previous slice, which 6.1.2 forbids",
                    ));
                }
                if first > covered {
                    return Err(refusal(
                        "a macroblock that no slice encloses, which 6.1.2.2's restricted slice structure forbids",
                    ));
                }
                previous_first = Some(first);
                covered = end;
            }
        }
    }
    // 6.1.2.2: every macroblock of the picture lies in a slice. When the
    // picture's bytes ran out first, the stream was cut short, and the
    // last slice's end of data counted as 6.2.4's 23 zero bits.
    if covered < mb_count {
        if ended_at_code {
            return Err(refusal(
                "a macroblock that no slice encloses, which 6.1.2.2's restricted slice structure forbids",
            ));
        }
        return Err(truncated());
    }
    // 6.3.11: the downloaded matrices replace the previous values for
    // every later picture, so they go back to the caller once the picture
    // has decoded and never on a refusal.
    *matrices = QuantMatrices {
        intra: params.intra_matrix,
        non_intra: params.non_intra_matrix,
        chroma_intra: params.chroma_intra_matrix,
        chroma_non_intra: params.chroma_non_intra_matrix,
    };
    Ok((frame, parity, coding_type))
}

/// The reference fields of a field picture, 7.6.2.1, with 6.1.1.4.1's
/// rules for the second field of a coded frame, each reference checked
/// against the picture's dimensions.
///
/// A P first field reads both fields of `forward`, the most recently
/// decoded reference field of each parity. A P second field reads the
/// field of the other parity from its own first field, the most recently
/// decoded reference field, and the field of its own parity from
/// `forward`, unless the first field is an I field, when 7.6.3.5 allows
/// it the first field alone. A B field reads the fields of `forward` and
/// `backward`, the two most recently reconstructed reference frames, and
/// needs `backward` as a B frame picture does. An I field reads none.
#[allow(clippy::too_many_arguments)]
fn field_layout<'a>(
    coding_type: PictureCodingType,
    parity: FieldParity,
    first: Option<&'a FirstField>,
    forward: Option<&'a Frame>,
    backward: Option<&'a Frame>,
    mb_width: usize,
    mb_height: usize,
) -> Result<FieldLayout<'a>, VideoError> {
    if forward.is_some_and(|reference| !reference_matches(reference, mb_width, mb_height)) {
        return Err(refusal(
            "a forward reference whose dimensions differ from the picture's",
        ));
    }
    if backward.is_some_and(|reference| !reference_matches(reference, mb_width, mb_height)) {
        return Err(refusal(
            "a backward reference whose dimensions differ from the picture's",
        ));
    }
    let none = FieldReferences {
        top: None,
        bottom: None,
    };
    let both = |frame: Option<&'a Frame>| FieldReferences {
        top: frame,
        bottom: frame,
    };
    let mut layout = FieldLayout {
        parity,
        forward: none,
        backward: none,
        after_intra_first: false,
    };
    if let Some(first) = first {
        if !reference_matches(&first.frame, mb_width, mb_height) {
            return Err(refusal(
                "a first field whose frame dimensions differ from the picture's",
            ));
        }
        // 6.1.1.4.1 and 6.3.10: "the next field must be of opposite
        // parity".
        if first.parity == parity {
            return Err(refusal(
                "a second field picture of its first field's parity, which 6.1.1.4.1 and 6.3.10 forbid",
            ));
        }
        // 6.3.10: both fields share the picture_coding_type, "except
        // where the first encoded field is an I-picture in which case the
        // second may be either an I-picture or a P-picture".
        let allowed = first.coding_type == coding_type
            || (first.coding_type == PictureCodingType::Intra
                && coding_type == PictureCodingType::Predictive);
        if !allowed {
            return Err(refusal(
                "a second field picture whose picture_coding_type its first field's does not allow, which 6.3.10 forbids",
            ));
        }
    }
    match coding_type {
        PictureCodingType::Intra => {}
        PictureCodingType::Predictive => {
            let first_frame = first.map(|first| &first.frame);
            match first {
                // 7.6.3.5: a P second field after an I first field
                // predicts from the I field alone.
                Some(first) if first.coding_type == PictureCodingType::Intra => {
                    layout.after_intra_first = true;
                    layout.forward = with_field(none, opposite(parity), first_frame);
                }
                _ => {
                    if forward.is_none() {
                        return Err(refusal(
                            "a P field picture without a forward reference, which 7.6.2.1's field prediction reads",
                        ));
                    }
                    layout.forward = match first_frame {
                        // 7.6.2.1: the second field's other parity is the
                        // frame's own first field, the most recent
                        // reference field.
                        Some(_) => with_field(both(forward), opposite(parity), first_frame),
                        None => both(forward),
                    };
                }
            }
        }
        PictureCodingType::Bidirectional => {
            if backward.is_none() {
                return Err(refusal(
                    "a B field picture without a backward reference, which 7.6.2.1's prediction from the two most recent reference frames reads",
                ));
            }
            layout.forward = both(forward);
            layout.backward = both(backward);
        }
    }
    Ok(layout)
}

/// `references` with the field of `parity` replaced by `frame`'s.
fn with_field<'a>(
    references: FieldReferences<'a>,
    parity: FieldParity,
    frame: Option<&'a Frame>,
) -> FieldReferences<'a> {
    match parity {
        FieldParity::Top => FieldReferences {
            top: frame,
            ..references
        },
        FieldParity::Bottom => FieldReferences {
            bottom: frame,
            ..references
        },
    }
}

/// The reference frames a picture of `coding_type` predicts from, 7.6.2,
/// each checked against the picture's dimensions.
///
/// 7.6.2.2: a P picture's prediction reads the most recently
/// reconstructed reference frame, which the session hands in as
/// `forward`, and a P picture without one is refused by name. A B
/// picture's predictions read the two most recently reconstructed
/// reference frames, the more recent as `backward` and the earlier as
/// `forward`. Every B picture needs the more recent one, so a B picture
/// without it is refused by name, while the earlier one is needed only by
/// a forward prediction and is refused there when it is absent. An I
/// picture reads neither reference.
///
/// A reference is a reconstructed frame of this sequence, so its planes
/// have this picture's macroblock dimensions. One of any other shape
/// would place every prediction at the wrong samples, or read past its
/// planes, so it is refused by name.
fn picture_references<'a>(
    coding_type: PictureCodingType,
    forward: Option<&'a Frame>,
    backward: Option<&'a Frame>,
    mb_width: usize,
    mb_height: usize,
) -> Result<References<'a>, VideoError> {
    let checked_forward = || -> Result<Option<&'a Frame>, VideoError> {
        match forward {
            Some(reference) if !reference_matches(reference, mb_width, mb_height) => Err(refusal(
                "a forward reference whose dimensions differ from the picture's",
            )),
            other => Ok(other),
        }
    };
    match coding_type {
        PictureCodingType::Intra => Ok(References {
            forward: None,
            backward: None,
        }),
        PictureCodingType::Predictive => {
            if forward.is_none() {
                return Err(refusal(
                    "a P picture without a forward reference, which 7.6.2.2's frame prediction reads",
                ));
            }
            Ok(References {
                forward: checked_forward()?,
                backward: None,
            })
        }
        PictureCodingType::Bidirectional => {
            let backward = backward.ok_or_else(|| {
                refusal(
                    "a B picture without a backward reference, which 7.6.2.2's prediction from the two most recent reference frames reads",
                )
            })?;
            if !reference_matches(backward, mb_width, mb_height) {
                return Err(refusal(
                    "a backward reference whose dimensions differ from the picture's",
                ));
            }
            Ok(References {
                forward: checked_forward()?,
                backward: Some(backward),
            })
        }
    }
}

/// Whether `reference` has the planes of a frame of `mb_width` by
/// `mb_height` macroblocks in 4:2:0, the shape [`Frame::new`] gives.
fn reference_matches(reference: &Frame, mb_width: usize, mb_height: usize) -> bool {
    let luma = mb_width.checked_mul(16).zip(mb_height.checked_mul(16));
    let chroma_len = mb_width.checked_mul(8).and_then(|width| {
        mb_height
            .checked_mul(8)
            .and_then(|height| width.checked_mul(height))
    });
    match (luma, chroma_len) {
        (Some((width, height)), Some(chroma_len)) => {
            reference.width == width
                && reference.height == height
                && width.checked_mul(height) == Some(reference.y.len())
                && reference.cb.len() == chroma_len
                && reference.cr.len() == chroma_len
        }
        _ => false,
    }
}

/// 6.3.10's rules for the f_codes of an I picture: f_code[1][t] is not
/// used and shall be 15, and without concealment motion vectors
/// f_code[0][t] shall be 15 as well.
fn check_intra_f_codes(params: &PictureParams) -> Result<(), VideoError> {
    let [forward, backward] = params.f_code;
    if backward != [15, 15] {
        return Err(refusal(
            "a backward f_code other than 15 in an I picture, which 6.3.10 forbids",
        ));
    }
    if !params.concealment_motion_vectors && forward != [15, 15] {
        return Err(refusal(
            "a forward f_code other than 15 in an I picture without concealment motion vectors, which 6.3.10 forbids",
        ));
    }
    Ok(())
}

/// The sequence level refusals of this slice, checked before any parse.
fn check_sequence(sequence: &SequenceParams) -> Result<(), VideoError> {
    if sequence.scalable {
        return Err(refusal(
            "a scalable sequence, which this slice does not read",
        ));
    }
    match sequence.chroma_format {
        ChromaFormat::Chroma420 => {}
        ChromaFormat::Chroma422 => {
            return Err(refusal(
                "a 4:2:2 macroblock structure, which this slice does not read",
            ));
        }
        ChromaFormat::Chroma444 => {
            return Err(refusal(
                "a 4:4:4 macroblock structure, which this slice does not read",
            ));
        }
    }
    if sequence.horizontal_size == 0 || sequence.vertical_size == 0 {
        return Err(refusal(
            "a coded size of zero, which the specification forbids",
        ));
    }
    // 6.3.3: each size is a 14 bit value, the 12 bits of the sequence
    // header under the 2 of the sequence extension.
    if sequence.horizontal_size > 0x3FFF {
        return Err(refusal("a horizontal_size above the 14 bits of 6.3.3"));
    }
    if sequence.vertical_size > 0x3FFF {
        return Err(refusal("a vertical_size above the 14 bits of 6.3.3"));
    }
    // Table 8-11, printed p. 114: the Main profile at High level, the
    // larger of the two levels PS3.5 8.2.5 and 8.2.6 admit, bounds a
    // picture at 1920 samples per line and 1088 lines per frame. Both
    // checks come before any allocation, so a size the syntax can carry
    // but the profile cannot never sizes a frame. 1088 lines also keeps
    // the picture below the 2800 that 6.2.4's
    // slice_vertical_position_extension needs.
    if sequence.horizontal_size > 1920 {
        return Err(refusal(
            "a horizontal_size above the 1920 samples per line of Table 8-11's Main profile at High level",
        ));
    }
    if sequence.vertical_size > 1088 {
        return Err(refusal(
            "a vertical_size above the 1088 lines per frame of Table 8-11's Main profile at High level",
        ));
    }
    Ok(())
}

/// 6.3.3's mb_width, (horizontal_size + 15) / 16.
fn mb_width_of(sequence: &SequenceParams) -> Result<usize, VideoError> {
    let width = sequence
        .horizontal_size
        .checked_add(15)
        .ok_or_else(|| refusal("a coded width this build does not address"))?
        / 16;
    usize::try_from(width).map_err(|_| refusal("a coded width this build does not address"))
}

/// 6.3.3's mb_height for a frame picture: (vertical_size + 15) / 16 for a
/// progressive sequence and 2 * ((vertical_size + 31) / 32) for an
/// interlaced one.
fn mb_height_of(sequence: &SequenceParams) -> Result<usize, VideoError> {
    let height = if sequence.progressive {
        sequence
            .vertical_size
            .checked_add(15)
            .ok_or_else(|| refusal("a coded height this build does not address"))?
            / 16
    } else {
        (sequence
            .vertical_size
            .checked_add(31)
            .ok_or_else(|| refusal("a coded height this build does not address"))?
            / 32)
            .checked_mul(2)
            .ok_or_else(|| refusal("a coded height this build does not address"))?
    };
    usize::try_from(height).map_err(|_| refusal("a coded height this build does not address"))
}

/// Every start code prefix position in `data`, 6.2.1: the three bytes
/// 00 00 01. The scan steps past each prefix it finds, so the byte that
/// follows a prefix is never re-examined as a prefix position.
fn start_codes(data: &[u8]) -> Vec<usize> {
    let mut codes = Vec::new();
    let mut position = 0usize;
    while position + 2 < data.len() {
        if data.get(position) == Some(&0)
            && data.get(position + 1) == Some(&0)
            && data.get(position + 2) == Some(&1)
        {
            codes.push(position);
            position += 3;
        } else {
            position += 1;
        }
    }
    codes
}

/// 5.2.3's next_start_code() from a byte boundary: any number of zero
/// stuffing bytes may stand before a start code, so this steps over them
/// to the prefix and returns its position. A non zero byte is no stuffing
/// and is refused by name, and bytes that run out before a prefix are a
/// truncated picture.
fn skip_stuffing(data: &[u8], from: usize) -> Result<usize, VideoError> {
    let mut position = from;
    loop {
        if data.get(position) == Some(&0)
            && data.get(position + 1) == Some(&0)
            && data.get(position + 2) == Some(&1)
        {
            return Ok(position);
        }
        match data.get(position) {
            Some(&0) => position += 1,
            Some(_) => {
                return Err(refusal(
                    "a non zero byte where next_start_code() permits only zero stuffing",
                ));
            }
            None => return Err(truncated()),
        }
    }
}

/// The start code that opens at `position`, its last byte, when the full
/// four bytes are present.
fn code_at(data: &[u8], position: usize) -> Option<u8> {
    if data.get(position) == Some(&0)
        && data.get(position + 1) == Some(&0)
        && data.get(position + 2) == Some(&1)
    {
        data.get(position + 3).copied()
    } else {
        None
    }
}

/// 6.2.3's picture_header for an I, a P or a B picture. Returns the byte
/// position of the next start code, 6.3.9's next_start_code(), with the
/// picture coding type.
fn parse_picture_header(picture: &[u8]) -> Result<(usize, PictureCodingType), VideoError> {
    read_picture_header(picture)
        .map_err(|error| cut_by_start_code(error, "a picture header that a start code cuts short"))
}

/// A [`Vlc`] read that met a start code prefix where data was expected,
/// renamed for the structure the start code cut short. A structure that
/// the end of the stream cuts is [`VideoError::Truncated`] instead, so one
/// cut keeps one name wherever the next start code falls.
fn cut_by_start_code(error: VideoError, reason: &'static str) -> VideoError {
    match error {
        VideoError::Malformed {
            reason: read_reason,
            ..
        } if read_reason == START_CODE_PREFIX => refusal(reason),
        other => other,
    }
}

/// [`parse_picture_header`]'s fields, before a start code cut is named.
fn read_picture_header(picture: &[u8]) -> Result<(usize, PictureCodingType), VideoError> {
    let header = picture
        .get(4..)
        .ok_or_else(|| refusal("a picture shorter than its picture start code"))?;
    let mut vlc = Vlc::new(header);
    let _temporal_reference = vlc.bits(10)?;
    let coding_type = vlc.bits(3)?;
    let _vbv_delay = vlc.bits(16)?;
    let coding = match coding_type {
        0b001 => PictureCodingType::Intra,
        0b010 | 0b011 => {
            // 6.2.3: full_pel_forward_vector, which shall be 0, and
            // forward_f_code, which shall be 111, 6.3.10.
            let full_pel_forward = vlc.flag()?;
            let forward_f_code = vlc.bits(3)?;
            if full_pel_forward {
                return Err(refusal(
                    "a full_pel_forward_vector of one, which shall be zero",
                ));
            }
            if forward_f_code != 0b111 {
                return Err(refusal("a forward_f_code, which shall be 111"));
            }
            if coding_type == 0b011 {
                let full_pel_backward = vlc.flag()?;
                let backward_f_code = vlc.bits(3)?;
                if full_pel_backward {
                    return Err(refusal(
                        "a full_pel_backward_vector of one, which shall be zero",
                    ));
                }
                if backward_f_code != 0b111 {
                    return Err(refusal("a backward_f_code, which shall be 111"));
                }
                PictureCodingType::Bidirectional
            } else {
                PictureCodingType::Predictive
            }
        }
        0b100 => {
            return Err(refusal(
                "a picture_coding_type of 100, which the specification forbids",
            ));
        }
        // Table 6-12: 000 is forbidden and 101 to 111 are reserved.
        0b000 => return Err(refusal("a forbidden picture_coding_type")),
        _ => return Err(refusal("a reserved picture_coding_type")),
    };
    // The extra_bit_picture loop: one 1 bit and eight payload bits per
    // round, closed by the lone 0 bit. The fixed fields before it are the
    // 29 bits of temporal_reference, picture_coding_type and vbv_delay,
    // a P picture adds the 4 of full_pel_forward_vector and
    // forward_f_code, and a B picture 4 more for its backward pair.
    let mut bits = match coding {
        PictureCodingType::Intra => 29u32,
        PictureCodingType::Predictive => 33u32,
        PictureCodingType::Bidirectional => 37u32,
    };
    while vlc.flag()? {
        let _content_description_data = vlc.bits(8)?;
        bits = bits
            .checked_add(9)
            .ok_or_else(|| refusal("a picture header with too many extra bits"))?;
    }
    bits = bits
        .checked_add(1)
        .ok_or_else(|| refusal("a picture header with too many extra bits"))?;
    let byte = usize::try_from(
        bits.checked_add(7)
            .ok_or_else(|| refusal("a picture header with too many extra bits"))?
            / 8,
    )
    .map_err(|_| refusal("a picture header longer than this build addresses"))?;
    // The header's first bit sits after the four bytes of the picture
    // start code.
    Ok((byte + 4, coding))
}

/// 6.2.3.1's picture_coding_extension, which 6.3.1 puts immediately after
/// every picture header of an MPEG-2 stream. Returns the byte position of
/// the next start code.
fn parse_picture_coding_extension(
    picture: &[u8],
    position: usize,
    params: &mut PictureParams,
) -> Result<usize, VideoError> {
    read_picture_coding_extension(picture, position, params).map_err(|error| {
        cut_by_start_code(
            error,
            "a picture coding extension that a start code cuts short",
        )
    })
}

/// [`parse_picture_coding_extension`]'s fields, before a start code cut is
/// named.
fn read_picture_coding_extension(
    picture: &[u8],
    position: usize,
    params: &mut PictureParams,
) -> Result<usize, VideoError> {
    let position = skip_stuffing(picture, position)?;
    match code_at(picture, position) {
        Some(0xB5) => {}
        Some(_) => {
            return Err(refusal(
                "no picture coding extension where the specification requires one",
            ));
        }
        None => return Err(truncated()),
    }
    let fields = picture
        .get(position + 4..)
        .ok_or_else(|| refusal("a picture that ends inside its picture coding extension"))?;
    let mut vlc = Vlc::new(fields);
    let identifier = vlc.bits(4)?;
    if identifier != 0b1000 {
        return Err(refusal(
            "an extension whose identifier is not the picture coding extension",
        ));
    }
    // The four f_codes in bit order: forward horizontal, forward
    // vertical, backward horizontal, backward vertical. 6.3.10: f_code
    // takes 1 through 9 or 15, never 0, and 10 through 14 are reserved.
    params.f_code = [
        [read_f_code(&mut vlc)?, read_f_code(&mut vlc)?],
        [read_f_code(&mut vlc)?, read_f_code(&mut vlc)?],
    ];
    params.intra_dc_precision = vlc.bits(2)?;
    // Table 6-14: 11 is a frame picture, 01 the top field, 10 the bottom
    // field and 00 reserved.
    params.structure = match vlc.bits(2)? {
        0b11 => PictureStructure::Frame,
        0b01 => PictureStructure::TopField,
        0b10 => PictureStructure::BottomField,
        _ => return Err(refusal("a reserved picture_structure of 00")),
    };
    params.top_field_first = vlc.flag()?;
    params.frame_pred_frame_dct = vlc.flag()?;
    params.concealment_motion_vectors = vlc.flag()?;
    params.q_scale_type = vlc.flag()?;
    params.intra_vlc_format = vlc.flag()?;
    params.alternate_scan = vlc.flag()?;
    let _repeat_first_field = vlc.flag()?;
    let _chroma_420_type = vlc.flag()?;
    let _progressive_frame = vlc.flag()?;
    let mut bits = 34u32;
    if vlc.flag()? {
        // composite_display_flag set: the composite display fields of
        // 6.2.3.1, which play no part in decoding.
        let _v_axis = vlc.flag()?;
        let _field_sequence = vlc.bits(3)?;
        let _sub_carrier = vlc.flag()?;
        let _burst_amplitude = vlc.bits(7)?;
        let _sub_carrier_phase = vlc.bits(8)?;
        bits += 20;
    }
    let byte = usize::try_from(
        bits.checked_add(7).ok_or_else(|| {
            refusal("a picture coding extension longer than this build addresses")
        })? / 8,
    )
    .map_err(|_| refusal("a picture coding extension longer than this build addresses"))?;
    Ok(position + 4 + byte)
}

/// One four bit f_code of 6.2.3.1, with 6.3.10's range: 1 through 9 or 15,
/// never 0, and 10 through 14 reserved.
fn read_f_code(vlc: &mut Vlc) -> Result<u32, VideoError> {
    let f_code = vlc.bits(4)?;
    if f_code == 0 {
        return Err(refusal(
            "an f_code of zero, which the specification forbids",
        ));
    }
    if (10..=14).contains(&f_code) {
        return Err(refusal("a reserved f_code"));
    }
    Ok(f_code)
}

/// 6.2.2's extensions_and_user_data(2), everything between the picture
/// coding extension and the first slice: extension_data(2) and user_data
/// in any order and number, 6.2.2.2. The quant matrix extension of
/// 6.2.3.2 is read, and any other extension, reserved ones included, is
/// skipped to the next start code, Table 6-2's discard rule. user_data,
/// 6.2.2.2.2, plays no part in decoding and is skipped the same way. Zero
/// stuffing may stand before every start code, 5.2.3. Returns the byte
/// position of the first start code that opens neither.
fn parse_extensions_and_user_data(
    picture: &[u8],
    position: usize,
    sequence: &SequenceParams,
    params: &mut PictureParams,
) -> Result<usize, VideoError> {
    let mut position = skip_stuffing(picture, position)?;
    loop {
        match code_at(picture, position) {
            Some(0xB5) => {}
            Some(0xB2) => {
                position = next_start_code(picture, position + 4)?;
                continue;
            }
            Some(_) => return Ok(position),
            None => return Err(truncated()),
        }
        let fields = picture.get(position + 4..).ok_or_else(truncated)?;
        let mut vlc = Vlc::new(fields);
        let identifier = vlc.bits(4)?;
        if identifier != 0b0011 {
            // Not the quant matrix extension: discard its data to the
            // next start code.
            position = next_start_code(picture, position + 4)?;
            continue;
        }
        // Each matrix is 64 uimsbf8 entries, 512 bits, so the extension
        // ends byte aligned and the next start code follows whole bytes.
        // Four bits of identifier and four load bits open it. A download
        // that a start code cuts is named for the extension it cut.
        let bits = (|| -> Result<u32, VideoError> {
            let mut bits = 8u32;
            if vlc.flag()? {
                let matrix = read_matrix(&mut vlc, true)?;
                // 6.3.11: the new intra values serve the chroma intra matrix
                // too, which a later load may replace.
                params.intra_matrix = matrix;
                params.chroma_intra_matrix = matrix;
                bits += 512;
            }
            if vlc.flag()? {
                let matrix = read_matrix(&mut vlc, false)?;
                params.non_intra_matrix = matrix;
                params.chroma_non_intra_matrix = matrix;
                bits += 512;
            }
            let load_chroma_intra = vlc.flag()?;
            if load_chroma_intra && sequence.chroma_format == ChromaFormat::Chroma420 {
                return Err(refusal(
                    "a load_chroma_intra_quantiser_matrix of one under 4:2:0, which 6.3.11 forbids",
                ));
            }
            if load_chroma_intra {
                params.chroma_intra_matrix = read_matrix(&mut vlc, true)?;
                bits += 512;
            }
            let load_chroma_non_intra = vlc.flag()?;
            if load_chroma_non_intra && sequence.chroma_format == ChromaFormat::Chroma420 {
                return Err(refusal(
                    "a load_chroma_non_intra_quantiser_matrix of one under 4:2:0, which 6.3.11 forbids",
                ));
            }
            if load_chroma_non_intra {
                params.chroma_non_intra_matrix = read_matrix(&mut vlc, false)?;
                bits += 512;
            }
            Ok(bits)
        })()
        .map_err(|error| {
            cut_by_start_code(error, "a quant matrix extension that a start code cuts short")
        })?;
        let byte = usize::try_from(
            bits.checked_add(7).ok_or_else(|| {
                refusal("a quant matrix extension longer than this build addresses")
            })? / 8,
        )
        .map_err(|_| refusal("a quant matrix extension longer than this build addresses"))?;
        position = skip_stuffing(picture, position + 4 + byte)?;
    }
}

/// The first start code prefix at or after `from`, 6.2.1, past the data
/// of an extension or user data that this slice discards. Bytes that run
/// out first are a truncated picture.
fn next_start_code(picture: &[u8], from: usize) -> Result<usize, VideoError> {
    let mut position = from;
    while position + 2 < picture.len() {
        if picture.get(position) == Some(&0)
            && picture.get(position + 1) == Some(&0)
            && picture.get(position + 2) == Some(&1)
        {
            return Ok(position);
        }
        position += 1;
    }
    Err(truncated())
}

/// One 64 entry quantiser matrix of 6.2.3.2, read in the bitstream's
/// zigzag order and returned in raster order through
/// [`matrix_from_download`], 7.3.1.
fn read_matrix(vlc: &mut Vlc, intra: bool) -> Result<[i32; 64], VideoError> {
    let mut download = [0u8; 64];
    for slot in download.iter_mut() {
        let entry = vlc.bits(8)?;
        *slot = u8::try_from(entry).map_err(|_| refusal("a quantiser matrix entry above 255"))?;
    }
    matrix_from_download(&download, intra)
}

/// 6.2.4's slice: the slice header, then the macroblock loop until the
/// next start code. `row` is the zero based macroblock row,
/// slice_vertical_position minus one. Returns the macroblock address of
/// the slice's first macroblock and the address one past its last, so the
/// picture can check 6.1.2's order, overlap and coverage rules.
fn decode_slice(
    window: &[u8],
    params: &PictureParams,
    coding_type: PictureCodingType,
    layout: Layout<'_>,
    mb_width: usize,
    row: usize,
    frame: &mut Frame,
) -> Result<(usize, usize), VideoError> {
    let mut vlc = Vlc::new(window);
    // 6.2.4 and 6.3.16: quantiser_scale_code is five bits, 1 to 31, zero
    // forbidden, and holds until the next one in the slice or a macroblock.
    let mut scale_code = vlc.bits(5)?;
    if scale_code == 0 {
        return Err(refusal(
            "a quantiser_scale_code of zero, which the specification forbids",
        ));
    }
    // The optional slice extension block, entered when the bit after
    // quantiser_scale_code is 1. That bit is slice_extension_flag itself
    // when the block is present and the closing extra_bit_slice 0 when it
    // is not, so one bit is consumed either way. Inside the block, each
    // extra_bit_slice 1 carries eight bits of extra_information_slice,
    // which 6.3.16 says to discard, and the 0 that ends the while loop is
    // the closing extra_bit_slice itself, so nothing is read after it.
    // 6.3.16: intra_slice, slice_picture_id_enable and slice_picture_id
    // are not used by the decoding process.
    if vlc.flag()? {
        let _intra_slice = vlc.flag()?;
        let _slice_picture_id_enable = vlc.flag()?;
        let _slice_picture_id = vlc.bits(6)?;
        while vlc.flag()? {
            let _extra_information_slice = vlc.bits(8)?;
        }
    }
    // 7.2.1: the DC predictors of Table 7-2 reset at the start of every
    // slice, and 7.6.3 resets the motion vector predictors to zero with
    // them.
    let mut dc_predictors = DcPredictors::new(params.intra_dc_precision)?;
    // PMV[r][s][t] of 7.6.3, Table 7-7: r 0 the first motion vector of
    // the macroblock and r 1 the second, s 0 forward and s 1 backward,
    // t 0 horizontal and t 1 vertical.
    let mut mv_predictors = [[[0i32; 2]; 2]; 2];

    // The first macroblock address of the row is
    // previous_macroblock_address + macroblock_address_increment with
    // previous_macroblock_address one before the row's first, 6.2.5 and
    // 6.3.17.
    let row_start = row
        .checked_mul(mb_width)
        .ok_or_else(|| refusal("a macroblock row address that overflows"))?;
    let row_start = i64::from(
        u32::try_from(row_start).map_err(|_| refusal("a macroblock row address that overflows"))?,
    );
    let row_end = row_start
        .checked_add(i64::from(
            u32::try_from(mb_width)
                .map_err(|_| refusal("a macroblock row address that overflows"))?,
        ))
        .ok_or_else(|| refusal("a macroblock row address that overflows"))?;
    let mut previous_address = row_start - 1;
    // The address of the slice's first macroblock, once decoded.
    let mut first_address: Option<i64> = None;
    // The prediction directions of the previous macroblock, which 7.6.6.4
    // hands a skipped macroblock of a B picture, None after an intra
    // macroblock. A skipped macroblock carries them on unchanged.
    let mut previous_directions: Option<Directions> = None;
    // 6.2.4's do-while and 6.1.2: every slice holds at least one
    // macroblock, so a slice whose data is already at the next start code
    // is refused by name.
    if vlc.at_start_code_prefix() {
        return Err(refusal("a slice with no macroblock, which 6.1.2 forbids"));
    }
    loop {
        // 6.2.5: the macroblock escapes, each worth 33, then the
        // macroblock_address_increment itself, 6.3.17.
        let mut escapes = 0u32;
        let increment = loop {
            match decode_macroblock_address_increment(&mut vlc)? {
                MacroblockAddress::Escape => {
                    escapes = escapes
                        .checked_add(1)
                        .ok_or_else(|| refusal("a macroblock_address_increment that overflows"))?;
                }
                MacroblockAddress::Increment(value) => {
                    let increment = escapes
                        .checked_mul(33)
                        .and_then(|sum| sum.checked_add(value))
                        .ok_or_else(|| refusal("a macroblock_address_increment that overflows"))?;
                    break increment;
                }
            }
        };
        let macroblock_address = previous_address
            .checked_add(i64::from(increment))
            .ok_or_else(|| refusal("a macroblock address that overflows"))?;
        if macroblock_address >= row_end {
            return Err(refusal("a macroblock address past the end of its row"));
        }
        // 6.3.17: except at the start of a slice, an increment above one
        // skips macroblock_address - previous_macroblock_address - 1
        // macroblocks. An I picture refuses them, 6.3.17's scalable
        // exception aside, and a P picture predicts each one per 7.6.6.
        // At the start of a slice previous_macroblock_address is
        // mb_row * mb_width - 1, so an increment above one there places
        // the slice's first macroblock mid row, which 6.3.16 allows
        // because slices may start anywhere.
        if increment > 1 && first_address.is_some() {
            if coding_type == PictureCodingType::Intra {
                return Err(refusal(
                    "a skipped macroblock in an I picture, which the specification allows only in the scalable cases",
                ));
            }
            let mut skipped = previous_address
                .checked_add(1)
                .ok_or_else(|| refusal("a macroblock address that overflows"))?;
            while skipped < macroblock_address {
                let skipped_x = usize::try_from(skipped - row_start)
                    .map_err(|_| refusal("a macroblock address outside its row"))?;
                // 7.6.3.5: a P second field after an I first field "shall
                // be no skipped macroblocks", because 7.6.6.1 predicts one
                // from the field of its own parity.
                if layout.after_intra_first() {
                    return Err(refusal(
                        "a skipped macroblock in a P second field after an I first field, which 7.6.3.5 forbids",
                    ));
                }
                // 7.2.1: the DC predictors reset whenever a macroblock is
                // skipped.
                dc_predictors.reset(params.intra_dc_precision)?;
                let prediction = if coding_type == PictureCodingType::Bidirectional {
                    // 6.3.17: no skipped macroblock immediately follows an
                    // intra macroblock in a B picture, because 7.6.6.4
                    // takes the skipped macroblock's directions from the
                    // previous one and an intra macroblock has none.
                    let directions = previous_directions.ok_or_else(|| {
                        refusal(
                            "a skipped macroblock after an intra macroblock in a B picture, which 6.3.17 forbids",
                        )
                    })?;
                    // 7.6.6.4's B frame picture: Frame-based, the previous
                    // macroblock's directions, the predictors unaffected
                    // and the vectors taken directly from PMV[0][s].
                    // 7.6.6.3's B field picture is the same, Field-based
                    // from the field of the macroblock's own parity.
                    let [[forward_pmv, backward_pmv], _] = mv_predictors;
                    predict_macroblock(
                        layout,
                        skipped_x,
                        row,
                        directions
                            .forward
                            .then_some(layout.same_parity(vector_of(forward_pmv))),
                        directions
                            .backward
                            .then_some(layout.same_parity(vector_of(backward_pmv))),
                        params.top_field_first,
                    )?
                } else {
                    // 7.6.6.2's P frame picture: Frame-based from the
                    // forward reference with the zero vector, and 7.6.3.4
                    // resets the predictors with it. 7.6.6.1's P field
                    // picture: Field-based from the field of the same
                    // parity with the zero vector, the predictors reset.
                    mv_predictors = [[[0; 2]; 2]; 2];
                    predict_macroblock(
                        layout,
                        skipped_x,
                        row,
                        Some(layout.same_parity(ZERO_VECTOR)),
                        None,
                        params.top_field_first,
                    )?
                };
                place_prediction(frame, params.structure, skipped_x, row, &prediction)?;
                skipped = skipped
                    .checked_add(1)
                    .ok_or_else(|| refusal("a macroblock address that overflows"))?;
            }
        }
        previous_address = macroblock_address;
        let first = *first_address.get_or_insert(macroblock_address);
        let mb_x = usize::try_from(macroblock_address - row_start)
            .map_err(|_| refusal("a macroblock address outside its row"))?;
        previous_directions = decode_macroblock(
            &mut vlc,
            params,
            coding_type,
            layout,
            &mut dc_predictors,
            &mut mv_predictors,
            &mut scale_code,
            mb_x,
            row,
            frame,
        )?;
        // 6.2.4's loop condition: the macroblocks end where nextbits() is
        // 23 zero bits, the stuffing and prefix of the next start code,
        // or where the picture's bytes end in zero stuffing. A stream cut
        // inside a syntax element refuses in that element's own read. A
        // stream cut at a macroblock boundary ends the slice here, and
        // the macroblocks it never reached are refused as Truncated by
        // decode_picture's coverage check, 6.1.2.2.
        if vlc.at_start_code_prefix() {
            let first = usize::try_from(first)
                .map_err(|_| refusal("a macroblock address outside its row"))?;
            let end = usize::try_from(macroblock_address + 1)
                .map_err(|_| refusal("a macroblock address outside its row"))?;
            return Ok((first, end));
        }
    }
}

/// 6.2.5's macroblock, decoded for an I, a P or a B frame or field
/// picture: an intra macroblock's reconstruction is the IDCT output alone,
/// and a non-intra macroblock's is 7.6.8's prediction from the reference
/// frames or fields plus the coefficient data, saturated. Returns the prediction
/// directions a following skipped macroblock of a B picture takes,
/// 7.6.6.4, or None for an intra macroblock.
#[allow(clippy::too_many_arguments)]
fn decode_macroblock(
    vlc: &mut Vlc,
    params: &PictureParams,
    coding_type: PictureCodingType,
    layout: Layout<'_>,
    dc_predictors: &mut DcPredictors,
    mv_predictors: &mut [[[i32; 2]; 2]; 2],
    scale_code: &mut u32,
    mb_x: usize,
    mb_y: usize,
    frame: &mut Frame,
) -> Result<Option<Directions>, VideoError> {
    let mb_type = decode_macroblock_type(vlc, coding_type)?;
    let field_picture = params.structure != PictureStructure::Frame;
    // 6.2.5.1: frame_motion_type is coded in a frame picture with
    // frame_pred_frame_dct 0 when motion is signalled. Table 6-17: 01 is
    // Field-based, 10 Frame-based and 11 Dual-Prime, and 00 is reserved.
    // With frame_pred_frame_dct 1, and in an intra macroblock, the field
    // is absent and Frame-based is assumed. field_motion_type is coded in
    // every field picture macroblock that signals motion. Table 6-18: 01
    // is Field-based, 10 16x8 MC and 11 Dual-Prime, and 00 is reserved.
    // Where it is absent, Table 7-10's footnote a assumes Field-based.
    let mut motion_type = if field_picture {
        MotionType::FieldBased
    } else {
        MotionType::FrameBased
    };
    if mb_type.motion_forward || mb_type.motion_backward {
        if field_picture {
            motion_type = match vlc.bits(2)? {
                0b01 => MotionType::FieldBased,
                0b10 => MotionType::SixteenByEight,
                0b11 => MotionType::DualPrime,
                _ => {
                    return Err(refusal("a reserved field_motion_type of 00"));
                }
            };
        } else if !params.frame_pred_frame_dct {
            motion_type = match vlc.bits(2)? {
                0b01 => MotionType::FieldBased,
                0b10 => MotionType::FrameBased,
                0b11 => MotionType::DualPrime,
                _ => {
                    return Err(refusal("a reserved frame_motion_type of 00"));
                }
            };
        }
    }
    // 7.6.1: dual prime shall only be used in P-pictures. Table B.3 gives
    // every motion compensated P macroblock a forward vector and none a
    // backward one, which is the single Dual prime row of Tables 7-13
    // and 7-14.
    if motion_type == MotionType::DualPrime && coding_type != PictureCodingType::Predictive {
        return Err(refusal(
            "dual prime prediction in a B picture, which 7.6.1 allows only in P pictures",
        ));
    }
    // 7.6.3.5: in a P second field after an I first field "Dual prime
    // prediction shall not be used", and "There shall be no macroblocks
    // that are coded with macroblock_motion_forward zero and
    // macroblock_intra zero", whose zero vector predicts from the field
    // of the same parity.
    if layout.after_intra_first() {
        if motion_type == MotionType::DualPrime {
            return Err(refusal(
                "dual prime in a P second field after an I first field, which 7.6.3.5 forbids",
            ));
        }
        if !mb_type.intra && !mb_type.motion_forward {
            return Err(refusal(
                "a macroblock with neither forward motion nor intra in a P second field after an I first field, which 7.6.3.5 forbids",
            ));
        }
    }
    // 6.2.5.1: dct_type is coded beside the motion type in a frame
    // picture when the macroblock is intra or pattern coded, and Table
    // 6-19 reads an absent dct_type as 0. A field picture never codes it,
    // because every block of a field is frame organised, 6.1.3.
    let mut dct_type = 0u32;
    if !field_picture && !params.frame_pred_frame_dct && (mb_type.intra || mb_type.pattern) {
        dct_type = vlc.bits(1)?;
    }
    if mb_type.quant {
        let code = vlc.bits(5)?;
        if code == 0 {
            return Err(refusal(
                "a quantiser_scale_code of zero, which the specification forbids",
            ));
        }
        *scale_code = code;
    }
    let scale = quantiser_scale(params.q_scale_type, *scale_code).ok_or_else(|| {
        refusal("a quantiser_scale_code of zero, which the specification forbids")
    })?;
    // 7.2.1: the DC predictors reset whenever a non-intra macroblock is
    // decoded, so an intra macroblock after one predicts its DC from the
    // reset value of Table 7-2.
    if !mb_type.intra {
        dc_predictors.reset(params.intra_dc_precision)?;
    }
    // 7.6.3.4: an intra macroblock without concealment motion vectors
    // resets every motion vector predictor to zero, in every picture.
    if mb_type.intra && !params.concealment_motion_vectors {
        *mv_predictors = [[[0; 2]; 2]; 2];
    }
    // 7.6.3.4 and 7.6.3.5: in a P picture, and only there, a non-intra
    // macroblock that codes no forward motion vector predicts with the
    // zero vector, and the predictors reset with it. Every non-intra
    // macroblock of a B picture codes a vector, Table B.4, and a B
    // picture's predictors reset only at a slice start and at an intra
    // macroblock without concealment vectors.
    if coding_type == PictureCodingType::Predictive && !mb_type.intra && !mb_type.motion_forward {
        *mv_predictors = [[[0; 2]; 2]; 2];
    }
    // 6.2.5: motion vectors for forward prediction, or the concealment
    // vector of an intra macroblock under concealment_motion_vectors,
    // then for backward prediction. An intra macroblock reads no
    // frame_motion_type or field_motion_type, so its concealment vector
    // decodes as Frame-based in a frame picture and as Field-based, with
    // its motion_vertical_field_select, in a field picture, Tables 7-13
    // and 7-14, and is not used for prediction, 7.6.3.9.
    let concealment = mb_type.intra && params.concealment_motion_vectors;
    let mut forward = None;
    if mb_type.motion_forward || concealment {
        forward = Some(motion_vectors(vlc, params, 0, motion_type, mv_predictors)?);
    }
    let mut backward = None;
    if mb_type.motion_backward {
        backward = Some(motion_vectors(vlc, params, 1, motion_type, mv_predictors)?);
    }
    // 7.6.3.3: Table 7-9's copies into PMV[1] once the macroblock's
    // vectors are decoded, the concealment vector counting as forward.
    update_other_predictors(
        params.structure,
        motion_type,
        mb_type.motion_forward || concealment,
        mb_type.motion_backward,
        mv_predictors,
    );
    if concealment {
        // 6.2.5: the marker_bit after a concealment vector shall be 1.
        if !vlc.flag()? {
            return Err(refusal("a marker_bit of zero, which shall be one"));
        }
    }
    // 6.3.17.4: pattern_code. An intra macroblock codes every block of
    // the 4:2:0 structure, and macroblock_pattern is 0 for it, so no
    // coded_block_pattern is coded.
    let mut pattern_code = [false; 6];
    if mb_type.intra {
        pattern_code = [true; 6];
    } else if mb_type.pattern {
        let cbp = decode_coded_block_pattern(vlc)?;
        // Table B.9's NOTE: the cbp 0 entry shall not be used with the
        // 4:2:0 chrominance structure, the only one this slice decodes.
        if cbp == 0 {
            return Err(refusal(
                "a coded_block_pattern of zero, which Table B.9 forbids under 4:2:0",
            ));
        }
        for (i, slot) in pattern_code.iter_mut().enumerate() {
            // 6.3.17.4: block i is coded when cbp's bit (5 - i) is set,
            // block 0 the most significant of the six.
            *slot = cbp & (1u32 << (5 - i)) != 0;
        }
    }
    // 7.6: the prediction every non-intra macroblock adds its residual
    // to. An intra macroblock forms no prediction, so p[y][x] is zero and
    // the final saturation alone removes negative values. A P macroblock
    // that codes no forward vector predicts with 7.6.3.5's zero vector,
    // Frame-based from the forward reference in a frame picture and
    // Field-based from the field of the same parity in a field picture.
    let (prediction, directions) = if mb_type.intra {
        (
            MacroblockPrediction {
                y: [0; 256],
                cb: [0; 64],
                cr: [0; 64],
            },
            None,
        )
    } else {
        let forward = match forward {
            None if coding_type == PictureCodingType::Predictive => {
                Some(layout.same_parity(ZERO_VECTOR))
            }
            other => other,
        };
        let directions = Directions {
            forward: forward.is_some(),
            backward: backward.is_some(),
        };
        (
            predict_macroblock(
                layout,
                mb_x,
                mb_y,
                forward,
                backward,
                params.top_field_first,
            )?,
            Some(directions),
        )
    };
    let MacroblockPrediction {
        y: prediction_y,
        cb: prediction_cb,
        cr: prediction_cr,
    } = prediction;
    let mult = intra_dc_mult(params.intra_dc_precision)
        .ok_or_else(|| refusal("an intra_dc_precision above 3"))?;
    let chroma_width = frame.chroma_width();
    for (i, coded) in pattern_code.iter().enumerate() {
        // Table 7-1: blocks 0 to 3 share cc 0, block 4 is cc 1 and
        // block 5 is cc 2.
        let cc = if i < 4 { 0 } else { i - 3 };
        // 7.6.8: the residual of a coded block, and f[y][x] zero for an
        // uncoded one, whose decoded samples are the prediction alone.
        let samples = if *coded {
            // 6.2.6 and 7.2: an intra block reads its quantised DC
            // through the DC predictor of its colour component, and a
            // non-intra block reads 7.2.2's coefficient codes alone,
            // whose first coefficient takes the '1s' first-code form.
            let qf = decode_block(
                vlc,
                mb_type.intra,
                params.intra_vlc_format,
                cc,
                dc_predictors,
                params.intra_dc_precision,
                params.alternate_scan,
            )?;
            // 7.4 with Table 7-5: an intra block dequantises with the
            // intra matrix, whose DC sees the DC precision's multiplier
            // alone, and a non-intra block with the non-intra matrix,
            // 6.3.11.
            let coefficients = inverse_quantise(
                &qf,
                mb_type.intra,
                mult,
                scale,
                if mb_type.intra {
                    &params.intra_matrix
                } else {
                    &params.non_intra_matrix
                },
            );
            idct(&coefficients)
        } else {
            NO_RESIDUAL
        };
        let structure = params.structure;
        match i {
            0..=3 => place_luma(
                frame,
                structure,
                mb_x,
                mb_y,
                i,
                dct_type,
                &samples,
                &prediction_y,
            )?,
            4 => place_chroma(
                &mut frame.cb,
                chroma_width,
                structure,
                mb_x,
                mb_y,
                &samples,
                &prediction_cb,
            )?,
            5 => place_chroma(
                &mut frame.cr,
                chroma_width,
                structure,
                mb_x,
                mb_y,
                &samples,
                &prediction_cr,
            )?,
            _ => return Err(refusal("a block number outside the 4:2:0 macroblock")),
        }
    }
    Ok(directions)
}

/// The reference frames of 7.6.2 that a picture's predictions read,
/// checked by [`picture_references`].
#[derive(Clone, Copy)]
struct References<'a> {
    /// The forward reference: a P picture's most recently reconstructed
    /// reference frame, or the earlier of a B picture's two.
    forward: Option<&'a Frame>,
    /// The backward reference, the more recent of a B picture's two.
    backward: Option<&'a Frame>,
}

/// The reference fields of one direction of a field picture, 7.6.2.1: the
/// frame whose top field motion_vertical_field_select 0 reads and the
/// frame whose bottom field 1 reads, which differ for a P second field.
#[derive(Clone, Copy)]
struct FieldReferences<'a> {
    top: Option<&'a Frame>,
    bottom: Option<&'a Frame>,
}

/// A field picture's prediction context, built by [`field_layout`].
#[derive(Clone, Copy)]
struct FieldLayout<'a> {
    /// The parity of the field this picture codes.
    parity: FieldParity,
    /// The forward reference fields.
    forward: FieldReferences<'a>,
    /// The backward reference fields, a B field's alone.
    backward: FieldReferences<'a>,
    /// A P second field after an I first field, 7.6.3.5, which predicts
    /// from the I field alone.
    after_intra_first: bool,
}

impl<'a> FieldLayout<'a> {
    /// The frame holding the reference field `select` of one direction,
    /// 7.6.4's motion_vertical_field_select. A reference field the
    /// picture does not have is refused by name, and in a P second field
    /// after an I first field the field of the same parity is 7.6.3.5's
    /// refusal.
    fn field(&self, backward: bool, select: FieldParity) -> Result<&'a Frame, VideoError> {
        if !backward && self.after_intra_first && select == self.parity {
            return Err(refusal(
                "a same parity field prediction in a P second field after an I first field, which 7.6.3.5 forbids",
            ));
        }
        let references = if backward {
            self.backward
        } else {
            self.forward
        };
        let reference = match select {
            FieldParity::Top => references.top,
            FieldParity::Bottom => references.bottom,
        };
        reference.ok_or_else(|| {
            refusal(if backward {
                "a backward field prediction without its reference field, which 7.6.2.1 reads"
            } else {
                "a forward field prediction without its reference field, which 7.6.2.1 reads"
            })
        })
    }
}

/// What a picture's predictions read: a frame picture's reference frames
/// or a field picture's reference fields.
#[derive(Clone, Copy)]
enum Layout<'a> {
    Frame(References<'a>),
    Field(FieldLayout<'a>),
}

impl Layout<'_> {
    /// Whether the picture is 7.6.3.5's P second field after an I first
    /// field.
    fn after_intra_first(&self) -> bool {
        match self {
            Layout::Frame(_) => false,
            Layout::Field(field) => field.after_intra_first,
        }
    }

    /// The prediction of a P macroblock with no forward vector, 7.6.3.5,
    /// and of a skipped macroblock, 7.6.6, with `vector`: Frame-based in
    /// a frame picture, and in a field picture Field-based from the
    /// reference field of the macroblock's own parity.
    fn same_parity(&self, vector: MotionVector) -> DirectionPrediction {
        match self {
            Layout::Frame(_) => DirectionPrediction::Frame(vector),
            Layout::Field(field) => DirectionPrediction::FieldPicture(FieldVector {
                select: field.parity,
                vector,
            }),
        }
    }
}

/// The prediction directions of one macroblock, which 7.6.6.4 hands a
/// following skipped macroblock of a B picture.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Directions {
    forward: bool,
    backward: bool,
}

/// 7.6.3.5's zero vector, and 7.6.6.2's for a skipped P macroblock.
const ZERO_VECTOR: MotionVector = MotionVector {
    horizontal: 0,
    vertical: 0,
};

/// A predictor pair PMV[r][s][1:0] read as the vector it holds, the
/// vector 7.6.6.4 gives a skipped B macroblock.
fn vector_of([horizontal, vertical]: [i32; 2]) -> MotionVector {
    MotionVector {
        horizontal,
        vertical,
    }
}

/// One field vector of Table 7-14's Field-based rows: the reference
/// field motion_vertical_field_select chose, 6.3.17.2, and the
/// reconstructed vector, whose vertical component counts field rows.
#[derive(Clone, Copy)]
struct FieldVector {
    select: FieldParity,
    vector: MotionVector,
}

/// One direction's prediction of a frame picture's macroblock, the rows
/// of Table 7-14.
#[derive(Clone, Copy)]
enum DirectionPrediction {
    /// Frame-based: vector'[0][s] for the whole frame.
    Frame(MotionVector),
    /// Field-based: vector'[0][s] predicts the top field of the
    /// macroblock and vector'[1][s] the bottom field, each from the
    /// reference field its motion_vertical_field_select chose.
    Field {
        top: FieldVector,
        bottom: FieldVector,
    },
    /// Dual prime, forward only: the encoded vector'[0][0] and the
    /// differential dmvector of 7.6.3.6, in a frame or a field picture.
    DualPrime {
        vector: MotionVector,
        dmvector: MotionVector,
    },
    /// Table 7-13's Field-based in a field picture: vector'[0][s] for the
    /// whole field macroblock from the reference field its
    /// motion_vertical_field_select chose.
    FieldPicture(FieldVector),
    /// Table 7-13's 16x8 MC: vector'[0][s] for the upper 16 by 8 region
    /// and vector'[1][s] for the lower, each from its own reference field.
    SixteenByEight {
        upper: FieldVector,
        lower: FieldVector,
    },
}

/// 6.2.5.2's motion_vectors(s) for one direction, under the prediction
/// mode Table 6-17 gives for `motion_type`, through 7.6.3.1's
/// reconstruction. Returns the direction's prediction.
///
/// Frame-based is motion_vector_count 1 with mv_format Frame, which
/// codes no motion_vertical_field_select, and is also the mode of an
/// intra macroblock's concealment vector, 6.3.17.1. Field-based in a
/// frame picture is motion_vector_count 2 with mv_format Field: each of
/// vector'[0][s] and vector'[1][s] follows its own
/// motion_vertical_field_select and decodes against its own predictor,
/// PMV[0][s] and PMV[1][s]. Dual-Prime is motion_vector_count 1,
/// mv_format Field and dmv 1, so no motion_vertical_field_select is
/// coded and each component's dmvector follows it, 6.2.5.2.1.
///
/// In a field picture, Table 6-18: Field-based is motion_vector_count 1
/// with mv_format Field, so one motion_vertical_field_select and one
/// vector, which is also an intra macroblock's concealment vector. 16x8
/// MC is motion_vector_count 2 with mv_format Field, a select and a
/// vector for each region against PMV[0][s] and PMV[1][s]. Dual-Prime is
/// as in a frame picture. A field vector of a field picture counts the
/// field's rows and its predictor is kept in the same unit, 7.6.3.1.
///
/// Only the predictors of the decoded vectors are updated here. Tables
/// 7-9 and 7-10 update the others by the prediction mode, which the
/// caller applies through [`update_other_predictors`] once every vector
/// of the macroblock is decoded, 7.6.3.3.
fn motion_vectors(
    vlc: &mut Vlc,
    params: &PictureParams,
    s: usize,
    motion_type: MotionType,
    mv_predictors: &mut [[[i32; 2]; 2]; 2],
) -> Result<DirectionPrediction, VideoError> {
    let structure = params.structure;
    let f_codes = params
        .f_code
        .get(s)
        .copied()
        .ok_or_else(|| refusal("a motion vector direction outside the two"))?;
    let [first, second] = mv_predictors;
    let first = first
        .get_mut(s)
        .ok_or_else(|| refusal("a motion vector direction outside the two"))?;
    let second = second
        .get_mut(s)
        .ok_or_else(|| refusal("a motion vector direction outside the two"))?;
    match motion_type {
        MotionType::FrameBased => {
            let (vector, _) =
                motion_vector(vlc, f_codes, first, MvFormat::Frame, false, structure)?;
            Ok(DirectionPrediction::Frame(vector))
        }
        MotionType::FieldBased if structure != PictureStructure::Frame => {
            let select = field_select(vlc)?;
            let (vector, _) =
                motion_vector(vlc, f_codes, first, MvFormat::Field, false, structure)?;
            Ok(DirectionPrediction::FieldPicture(FieldVector {
                select,
                vector,
            }))
        }
        MotionType::SixteenByEight => {
            let upper_select = field_select(vlc)?;
            let (upper, _) = motion_vector(vlc, f_codes, first, MvFormat::Field, false, structure)?;
            let lower_select = field_select(vlc)?;
            let (lower, _) =
                motion_vector(vlc, f_codes, second, MvFormat::Field, false, structure)?;
            Ok(DirectionPrediction::SixteenByEight {
                upper: FieldVector {
                    select: upper_select,
                    vector: upper,
                },
                lower: FieldVector {
                    select: lower_select,
                    vector: lower,
                },
            })
        }
        MotionType::FieldBased => {
            let top_select = field_select(vlc)?;
            let (top, _) = motion_vector(vlc, f_codes, first, MvFormat::Field, false, structure)?;
            let bottom_select = field_select(vlc)?;
            let (bottom, _) =
                motion_vector(vlc, f_codes, second, MvFormat::Field, false, structure)?;
            Ok(DirectionPrediction::Field {
                top: FieldVector {
                    select: top_select,
                    vector: top,
                },
                bottom: FieldVector {
                    select: bottom_select,
                    vector: bottom,
                },
            })
        }
        MotionType::DualPrime => {
            let (vector, dmvector) =
                motion_vector(vlc, f_codes, first, MvFormat::Field, true, structure)?;
            Ok(DirectionPrediction::DualPrime { vector, dmvector })
        }
    }
}

/// motion_vertical_field_select[r][s], 6.3.17.2: 0 reads the top
/// reference field and 1 the bottom.
fn field_select(vlc: &mut Vlc) -> Result<FieldParity, VideoError> {
    Ok(if vlc.flag()? {
        FieldParity::Bottom
    } else {
        FieldParity::Top
    })
}

/// The prediction mode of a macroblock: Table 6-17's frame_motion_type in
/// a frame picture, Frame-based where 6.2.5.1 codes none, and Table
/// 6-18's field_motion_type in a field picture, Field-based where none is
/// coded.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MotionType {
    /// 01 of either table. Two field vectors per direction in a frame
    /// picture, and one in a field picture.
    FieldBased,
    /// 10 of Table 6-17, or absent in a frame picture under
    /// frame_pred_frame_dct 1 and for an intra macroblock, one frame
    /// vector per direction.
    FrameBased,
    /// 10 of Table 6-18, a field picture's two field vectors per
    /// direction, one per 16 by 8 region.
    SixteenByEight,
    /// 11 of either table, one vector and a differential.
    DualPrime,
}

/// 7.6.3.3 with Tables 7-9 and 7-10, the predictors that the decoded
/// vectors leave behind, applied after every vector of the macroblock is
/// decoded. The mode that codes one vector per direction copies PMV[0][s]
/// into PMV[1][s] for each direction it codes, the intra row counting its
/// concealment vector as forward: Frame-based in a frame picture, Table
/// 7-9, and Field-based in a field picture, Table 7-10. Dual prime copies
/// the forward one in both. Field-based in a frame picture and 16x8 MC
/// update none, because their two vectors are both decoded. The reset
/// rows, an intra macroblock without concealment vectors and a P
/// macroblock with neither flag, are 7.6.3.4's and the caller's.
fn update_other_predictors(
    structure: PictureStructure,
    motion_type: MotionType,
    forward: bool,
    backward: bool,
    mv_predictors: &mut [[[i32; 2]; 2]; 2],
) {
    let [first, second] = mv_predictors;
    let one_vector = match motion_type {
        MotionType::FrameBased => true,
        MotionType::FieldBased => structure != PictureStructure::Frame,
        MotionType::SixteenByEight => false,
        MotionType::DualPrime => {
            second[0] = first[0];
            false
        }
    };
    if one_vector {
        if forward {
            second[0] = first[0];
        }
        if backward {
            second[1] = first[1];
        }
    }
}

/// 6.2.5.2.1's motion_vector(r, s) through 7.6.3.1's reconstruction
/// against `predictor`, PMV[r][s], which it updates. Returns
/// vector'[r][s][1:0] and, under dmv 1, dmvector[1:0], zero otherwise.
///
/// The syntax interleaves the components: motion_code[r][s][0], its
/// motion_residual, dmvector[0], then motion_code[r][s][1], its
/// motion_residual, dmvector[1]. Under mv_format Field the vertical
/// component is a field vector in a frame picture, so 7.6.3.1 halves the
/// predictor it reads and doubles the one it leaves, the frame-row unit
/// the predictor keeps. In a field picture, `structure` a field, every
/// vector and predictor counts the field's rows and neither is scaled.
fn motion_vector(
    vlc: &mut Vlc,
    [f_code_horizontal, f_code_vertical]: [u32; 2],
    predictor: &mut [i32; 2],
    mv_format: MvFormat,
    dmv: bool,
    structure: PictureStructure,
) -> Result<(MotionVector, MotionVector), VideoError> {
    let [predictor_horizontal, predictor_vertical] = *predictor;
    let (horizontal, updated_horizontal) = vector_component(
        vlc,
        f_code_horizontal,
        predictor_horizontal,
        mv_format,
        Component::Horizontal,
        structure,
    )?;
    let dm_horizontal = if dmv { decode_dmvector(vlc)? } else { 0 };
    let (vertical, updated_vertical) = vector_component(
        vlc,
        f_code_vertical,
        predictor_vertical,
        mv_format,
        Component::Vertical,
        structure,
    )?;
    let dm_vertical = if dmv { decode_dmvector(vlc)? } else { 0 };
    *predictor = [updated_horizontal, updated_vertical];
    Ok((
        MotionVector {
            horizontal,
            vertical,
        },
        MotionVector {
            horizontal: dm_horizontal,
            vertical: dm_vertical,
        },
    ))
}

/// 6.2.5.2.1's motion_code and motion_residual for one component,
/// through 7.6.3.1's reconstruction in a picture of `structure`, and the
/// updated predictor.
fn vector_component(
    vlc: &mut Vlc,
    f_code: u32,
    predictor: i32,
    mv_format: MvFormat,
    component: Component,
    structure: PictureStructure,
) -> Result<(i32, i32), VideoError> {
    if f_code == 15 {
        // 6.3.10: f_code 15 means the picture codes no vectors in this
        // direction, so one that arrives is a contradiction.
        return Err(refusal("an f_code of 15 where a motion vector is coded"));
    }
    let motion_code = decode_motion_code(vlc)?;
    // 6.2.5.2.1: the residual is coded when f_code is not 1 and the
    // motion_code is not 0, in r_size = f_code - 1 bits, 6.3.17.3.
    let residual = if f_code != 1 && motion_code != 0 {
        let r_size = f_code - 1;
        vlc.bits(
            u8::try_from(r_size).map_err(|_| refusal("an r_size above the 8 bits of 6.3.17.3"))?,
        )?
    } else {
        0
    };
    reconstruct_vector(
        f_code,
        motion_code,
        residual,
        predictor,
        mv_format,
        component,
        structure,
    )
}

/// 7.6.8's f[y][x] for an uncoded block or a skipped macroblock: no
/// coefficient data, so the decoded samples are the prediction alone.
const NO_RESIDUAL: [i32; 64] = [0; 64];

/// One macroblock's prediction p[y][x] of 7.6, in the frame organisation:
/// the 16 by 16 luminance samples and the 8 by 8 samples of each 4:2:0
/// chrominance plane, row by row.
struct MacroblockPrediction {
    y: [u8; 256],
    cb: [u8; 64],
    cr: [u8; 64],
}

/// One macroblock's final prediction, 7.6.7: the prediction of each
/// direction present, formed by [`predict_direction`], and in a B
/// picture with both present their average sample by sample,
/// `(forward + backward) // 2` of 7.6.7.1 to 7.6.7.3. A direction whose
/// reference is absent is refused by name.
fn predict_macroblock(
    layout: Layout<'_>,
    mb_x: usize,
    mb_y: usize,
    forward: Option<DirectionPrediction>,
    backward: Option<DirectionPrediction>,
    top_field_first: bool,
) -> Result<MacroblockPrediction, VideoError> {
    let predict = |mode: DirectionPrediction, backward: bool| match layout {
        Layout::Frame(references) => {
            let reference = if backward {
                references.backward.ok_or_else(|| {
                    refusal("a backward prediction without a backward reference, which 7.6.2 reads")
                })?
            } else {
                references.forward.ok_or_else(|| {
                    refusal("a forward prediction without a forward reference, which 7.6.2 reads")
                })?
            };
            predict_direction(reference, mb_x, mb_y, mode, top_field_first)
        }
        Layout::Field(field) => predict_field_picture(field, backward, mb_x, mb_y, mode),
    };
    let forward = match forward {
        Some(mode) => Some(predict(mode, false)?),
        None => None,
    };
    let backward = match backward {
        Some(mode) => Some(predict(mode, true)?),
        None => None,
    };
    match (forward, backward) {
        (Some(forward), Some(backward)) => {
            let mut combined = MacroblockPrediction {
                y: [0; 256],
                cb: [0; 64],
                cr: [0; 64],
            };
            combine_predictions(&forward.y, &backward.y, &mut combined.y)?;
            combine_predictions(&forward.cb, &backward.cb, &mut combined.cb)?;
            combine_predictions(&forward.cr, &backward.cr, &mut combined.cr)?;
            Ok(combined)
        }
        (Some(single), None) | (None, Some(single)) => Ok(single),
        (None, None) => Err(refusal(
            "a predicted macroblock with no prediction direction, which 7.6 needs",
        )),
    }
}

/// One direction's prediction of one macroblock from `reference`, 7.6.4,
/// in the frame organisation, by the Table 7-14 row `mode` names. A
/// vector that reads outside the reference is refused by name, 7.6.3.8's
/// restricted slice structure.
fn predict_direction(
    reference: &Frame,
    mb_x: usize,
    mb_y: usize,
    mode: DirectionPrediction,
    top_field_first: bool,
) -> Result<MacroblockPrediction, VideoError> {
    match mode {
        DirectionPrediction::Frame(vector) => predict_frame(reference, mb_x, mb_y, vector),
        DirectionPrediction::Field { top, bottom } => {
            let mut prediction = MacroblockPrediction {
                y: [0; 256],
                cb: [0; 64],
                cr: [0; 64],
            };
            predict_field(
                reference,
                mb_x,
                mb_y,
                FieldParity::Top,
                top,
                &mut prediction,
            )?;
            predict_field(
                reference,
                mb_x,
                mb_y,
                FieldParity::Bottom,
                bottom,
                &mut prediction,
            )?;
            Ok(prediction)
        }
        DirectionPrediction::DualPrime { vector, dmvector } => {
            let mut prediction = MacroblockPrediction {
                y: [0; 256],
                cb: [0; 64],
                cr: [0; 64],
            };
            for parity in [FieldParity::Top, FieldParity::Bottom] {
                predict_dual_prime_field(
                    reference,
                    mb_x,
                    mb_y,
                    parity,
                    vector,
                    dmvector,
                    top_field_first,
                    &mut prediction,
                )?;
            }
            Ok(prediction)
        }
        DirectionPrediction::FieldPicture(_) | DirectionPrediction::SixteenByEight { .. } => Err(
            refusal("a field picture prediction mode in a frame picture"),
        ),
    }
}

/// One direction's prediction of one macroblock of a field picture,
/// 7.6.4, by the Table 7-13 row `mode` names, in the field organisation
/// the macroblock's blocks use: 16 by 16 luminance samples of the field,
/// from field line 16 mb_y, and 8 by 8 of each chrominance field, from
/// chrominance field line 8 mb_y. `backward` picks the direction's
/// reference fields from `layout`. A vector that reads outside its
/// reference field is refused by name, 7.6.3.8.
///
/// Field-based reads the whole macroblock from the reference field its
/// select chose, with 7.6.7.2's 8 by 8 chrominance. 16x8 MC reads the
/// upper eight field lines with vector'[0][s] and the lower eight with
/// vector'[1][s], each from its own selected field, with 7.6.7.3's 8 by
/// 4 chrominance per region. Dual prime averages 7.6.7.4's same parity
/// prediction with vector'[0][0] and opposite parity prediction with
/// vector'[2][0], derived by 7.6.3.6 with Tables 7-11 and 7-12 for the
/// field's picture_structure, each read from the most recently decoded
/// reference field of that parity, 7.6.2.1.
fn predict_field_picture(
    layout: FieldLayout<'_>,
    backward: bool,
    mb_x: usize,
    mb_y: usize,
    mode: DirectionPrediction,
) -> Result<MacroblockPrediction, VideoError> {
    let mut prediction = MacroblockPrediction {
        y: [0; 256],
        cb: [0; 64],
        cr: [0; 64],
    };
    match mode {
        DirectionPrediction::FieldPicture(field) => {
            let reference = layout.field(backward, field.select)?;
            predict_field_region(reference, mb_x, mb_y, 0, 16, field, &mut prediction)?;
        }
        DirectionPrediction::SixteenByEight { upper, lower } => {
            for (first_line, region) in [(0, upper), (8, lower)] {
                let reference = layout.field(backward, region.select)?;
                predict_field_region(
                    reference,
                    mb_x,
                    mb_y,
                    first_line,
                    8,
                    region,
                    &mut prediction,
                )?;
            }
        }
        DirectionPrediction::DualPrime { vector, dmvector } => {
            let parity = layout.parity;
            let other = opposite(parity);
            let structure = match parity {
                FieldParity::Top => PictureStructure::TopField,
                FieldParity::Bottom => PictureStructure::BottomField,
            };
            // Table 7-11 reads top_field_first for a frame picture alone,
            // and 6.3.10 sets it to 0 in a field picture.
            let opposite_vector =
                dual_prime_opposite_vector(structure, false, parity, vector, dmvector)?;
            let same_reference = layout.field(backward, parity)?;
            let other_reference = layout.field(backward, other)?;
            let same_luma = Plane::field(
                &same_reference.y,
                same_reference.width,
                same_reference.height,
                parity,
            )?;
            let other_luma = Plane::field(
                &other_reference.y,
                other_reference.width,
                other_reference.height,
                other,
            )?;
            let overflow = || refusal("a macroblock address that overflows");
            let luma_x = mb_x.checked_mul(16).ok_or_else(overflow)?;
            let luma_y = mb_y.checked_mul(16).ok_or_else(overflow)?;
            let chroma_x = mb_x.checked_mul(8).ok_or_else(overflow)?;
            let chroma_y = mb_y.checked_mul(8).ok_or_else(overflow)?;
            dual_prime_prediction(
                &same_luma,
                &other_luma,
                luma_x,
                luma_y,
                vector,
                opposite_vector,
                16,
                16,
                &mut prediction.y,
            )?;
            // 7.6.3.7 scales the derived luminance vector, so the
            // derivation comes first and the scaling second.
            let same_chroma = chroma_vector(vector, ChromaFormat::Chroma420);
            let other_chroma = chroma_vector(opposite_vector, ChromaFormat::Chroma420);
            for (same_plane, other_plane, target) in [
                (&same_reference.cb, &other_reference.cb, &mut prediction.cb),
                (&same_reference.cr, &other_reference.cr, &mut prediction.cr),
            ] {
                let same_field = Plane::field(
                    same_plane,
                    same_reference.chroma_width(),
                    same_reference.chroma_height(),
                    parity,
                )?;
                let other_field = Plane::field(
                    other_plane,
                    other_reference.chroma_width(),
                    other_reference.chroma_height(),
                    other,
                )?;
                dual_prime_prediction(
                    &same_field,
                    &other_field,
                    chroma_x,
                    chroma_y,
                    same_chroma,
                    other_chroma,
                    8,
                    8,
                    target,
                )?;
            }
        }
        DirectionPrediction::Frame(_) | DirectionPrediction::Field { .. } => {
            return Err(refusal(
                "a frame picture prediction mode in a field picture",
            ));
        }
    }
    Ok(prediction)
}

/// One field prediction of `lines` luminance lines of a field picture's
/// macroblock, from macroblock line `first_line`, read from the field
/// `field.select` of `reference` with `field.vector`, and the matching
/// half as many chrominance lines with 7.6.3.7's scaled vector, written
/// to those lines of `prediction`. All lines count the field's rows.
fn predict_field_region(
    reference: &Frame,
    mb_x: usize,
    mb_y: usize,
    first_line: usize,
    lines: usize,
    field: FieldVector,
    prediction: &mut MacroblockPrediction,
) -> Result<(), VideoError> {
    let outside = || refusal("a prediction sample outside the macroblock");
    // The origin and extent of the region, checked: column 16 mb_x and
    // field line 16 mb_y + first_line, and half of each for chrominance.
    let at = |base: usize, scale: usize, offset: usize| {
        base.checked_mul(scale)
            .and_then(|start| start.checked_add(offset))
            .ok_or_else(|| refusal("a macroblock address that overflows"))
    };
    let luma_x = at(mb_x, 16, 0)?;
    let luma_y = at(mb_y, 16, first_line)?;
    let luma_start = at(first_line, 16, 0)?;
    let luma_end = at(first_line.checked_add(lines).ok_or_else(outside)?, 16, 0)?;
    let luma = Plane::field(
        &reference.y,
        reference.width,
        reference.height,
        field.select,
    )?;
    let luma_target = prediction
        .y
        .get_mut(luma_start..luma_end)
        .ok_or_else(outside)?;
    predict_block(&luma, luma_x, luma_y, field.vector, 16, lines, luma_target)?;
    let chroma = chroma_vector(field.vector, ChromaFormat::Chroma420);
    let chroma_first = first_line / 2;
    let chroma_lines = lines / 2;
    let chroma_x = at(mb_x, 8, 0)?;
    let chroma_y = at(mb_y, 8, chroma_first)?;
    let chroma_start = at(chroma_first, 8, 0)?;
    let chroma_end = at(
        chroma_first.checked_add(chroma_lines).ok_or_else(outside)?,
        8,
        0,
    )?;
    for (plane, target) in [
        (&reference.cb, &mut prediction.cb),
        (&reference.cr, &mut prediction.cr),
    ] {
        let chroma_field = Plane::field(
            plane,
            reference.chroma_width(),
            reference.chroma_height(),
            field.select,
        )?;
        let chroma_target = target
            .get_mut(chroma_start..chroma_end)
            .ok_or_else(outside)?;
        predict_block(
            &chroma_field,
            chroma_x,
            chroma_y,
            chroma,
            8,
            chroma_lines,
            chroma_target,
        )?;
    }
    Ok(())
}

/// 7.6.4's frame prediction of one macroblock, 7.6.2.2: the luminance
/// prediction through `predict_block` at the macroblock's corner, and the
/// chrominance through 7.6.3.7's vectors scaled for 4:2:0 at the chroma
/// corner, 7.6.7.1's 8 by 8.
fn predict_frame(
    reference: &Frame,
    mb_x: usize,
    mb_y: usize,
    vector: MotionVector,
) -> Result<MacroblockPrediction, VideoError> {
    let luma = Plane::frame(&reference.y, reference.width, reference.height)?;
    let mut prediction_y = [0u8; 256];
    predict_block(
        &luma,
        mb_x * 16,
        mb_y * 16,
        vector,
        16,
        16,
        &mut prediction_y,
    )?;
    // 7.6.3.7: 4:2:0 halves both components of the vector, with the
    // truncating division of 4.1.
    let chroma = chroma_vector(vector, ChromaFormat::Chroma420);
    let cb_plane = Plane::frame(
        &reference.cb,
        reference.chroma_width(),
        reference.chroma_height(),
    )?;
    let mut prediction_cb = [0u8; 64];
    predict_block(
        &cb_plane,
        mb_x * 8,
        mb_y * 8,
        chroma,
        8,
        8,
        &mut prediction_cb,
    )?;
    let cr_plane = Plane::frame(
        &reference.cr,
        reference.chroma_width(),
        reference.chroma_height(),
    )?;
    let mut prediction_cr = [0u8; 64];
    predict_block(
        &cr_plane,
        mb_x * 8,
        mb_y * 8,
        chroma,
        8,
        8,
        &mut prediction_cr,
    )?;
    Ok(MacroblockPrediction {
        y: prediction_y,
        cb: prediction_cb,
        cr: prediction_cr,
    })
}

/// 7.6.4's field prediction of one field of a frame picture's macroblock,
/// Table 7-14's Field-based rows: `parity` is the field of the macroblock
/// being predicted, its rows 0, 2 to 14 for the top and 1, 3 to 15 for
/// the bottom, and `field.select` the reference field read,
/// motion_vertical_field_select of 6.3.17.2, which need not be the same
/// parity.
///
/// The macroblock's field rows start at field row 8 * mb_y of the
/// reference field, and the vector's vertical component counts field
/// rows, 7.6.3.1's field-in-frame vector. 7.6.7.2 sizes the 4:2:0
/// chrominance prediction of each field at 8 samples by 4 lines, from
/// field row 4 * mb_y of the chrominance field, with 7.6.3.7's scaled
/// vector. Each field's rows are interleaved into the frame
/// organisation of `prediction`.
fn predict_field(
    reference: &Frame,
    mb_x: usize,
    mb_y: usize,
    parity: FieldParity,
    field: FieldVector,
    prediction: &mut MacroblockPrediction,
) -> Result<(), VideoError> {
    let luma = Plane::field(
        &reference.y,
        reference.width,
        reference.height,
        field.select,
    )?;
    let mut field_y = [0u8; 128];
    predict_block(
        &luma,
        mb_x * 16,
        mb_y * 8,
        field.vector,
        16,
        8,
        &mut field_y,
    )?;
    interleave_field(&field_y, 16, parity, &mut prediction.y)?;
    let chroma = chroma_vector(field.vector, ChromaFormat::Chroma420);
    for (plane, target) in [
        (&reference.cb, &mut prediction.cb),
        (&reference.cr, &mut prediction.cr),
    ] {
        let chroma_field = Plane::field(
            plane,
            reference.chroma_width(),
            reference.chroma_height(),
            field.select,
        )?;
        let mut field_c = [0u8; 32];
        predict_block(
            &chroma_field,
            mb_x * 8,
            mb_y * 4,
            chroma,
            8,
            4,
            &mut field_c,
        )?;
        interleave_field(&field_c, 8, parity, target)?;
    }
    Ok(())
}

/// 7.6.7.4's dual-prime prediction of one field of a frame picture's
/// macroblock, `parity` the field being predicted.
///
/// 7.6.3.6 and Table 7-14: the same parity prediction reads the
/// reference field of `parity` with the encoded vector'[0][0], and the
/// opposite parity prediction reads the other field of the same
/// reference frame with the derived vector, vector'[2][0] for the top
/// field and vector'[3][0] for the bottom, each from
/// [`dual_prime_opposite_vector`] with Table 7-11's m and Table 7-12's e
/// for that pair. 7.6.3.7 then scales every one of those luminance
/// vectors for chrominance, so the derivation comes first and the
/// scaling second. The two predictions average with `// 2`, 7.6.7.4, at
/// the field sizes of [`predict_field`].
#[allow(clippy::too_many_arguments)]
fn predict_dual_prime_field(
    reference: &Frame,
    mb_x: usize,
    mb_y: usize,
    parity: FieldParity,
    vector: MotionVector,
    dmvector: MotionVector,
    top_field_first: bool,
    prediction: &mut MacroblockPrediction,
) -> Result<(), VideoError> {
    let other = opposite(parity);
    let opposite_vector = dual_prime_opposite_vector(
        PictureStructure::Frame,
        top_field_first,
        parity,
        vector,
        dmvector,
    )?;
    let same_luma = Plane::field(&reference.y, reference.width, reference.height, parity)?;
    let other_luma = Plane::field(&reference.y, reference.width, reference.height, other)?;
    let mut field_y = [0u8; 128];
    dual_prime_prediction(
        &same_luma,
        &other_luma,
        mb_x * 16,
        mb_y * 8,
        vector,
        opposite_vector,
        16,
        8,
        &mut field_y,
    )?;
    interleave_field(&field_y, 16, parity, &mut prediction.y)?;
    let same_chroma = chroma_vector(vector, ChromaFormat::Chroma420);
    let other_chroma = chroma_vector(opposite_vector, ChromaFormat::Chroma420);
    for (plane, target) in [
        (&reference.cb, &mut prediction.cb),
        (&reference.cr, &mut prediction.cr),
    ] {
        let width = reference.chroma_width();
        let height = reference.chroma_height();
        let same_field = Plane::field(plane, width, height, parity)?;
        let other_field = Plane::field(plane, width, height, other)?;
        let mut field_c = [0u8; 32];
        dual_prime_prediction(
            &same_field,
            &other_field,
            mb_x * 8,
            mb_y * 4,
            same_chroma,
            other_chroma,
            8,
            4,
            &mut field_c,
        )?;
        interleave_field(&field_c, 8, parity, target)?;
    }
    Ok(())
}

/// The parity of the field opposite `parity`.
fn opposite(parity: FieldParity) -> FieldParity {
    match parity {
        FieldParity::Top => FieldParity::Bottom,
        FieldParity::Bottom => FieldParity::Top,
    }
}

/// Writes a field prediction of `width` samples per row into the frame
/// organisation of a macroblock prediction: field row j to frame row 2j
/// for the top field and 2j + 1 for the bottom.
fn interleave_field(
    field: &[u8],
    width: usize,
    parity: FieldParity,
    frame: &mut [u8],
) -> Result<(), VideoError> {
    let offset = match parity {
        FieldParity::Top => 0,
        FieldParity::Bottom => 1,
    };
    for (j, row) in field.chunks_exact(width).enumerate() {
        let start = j
            .checked_mul(2)
            .and_then(|line| line.checked_add(offset))
            .and_then(|line| line.checked_mul(width))
            .ok_or_else(|| refusal("a prediction sample outside the macroblock"))?;
        let end = start
            .checked_add(width)
            .ok_or_else(|| refusal("a prediction sample outside the macroblock"))?;
        match frame.get_mut(start..end) {
            Some(target) => target.copy_from_slice(row),
            None => return Err(refusal("a prediction sample outside the macroblock")),
        }
    }
    Ok(())
}

/// 7.6.6's skipped macroblock, and any prediction with no residual: every
/// block keeps the prediction alone, 7.6.8 with f[y][x] zero, in the
/// frame organisation, Table 6-19's skipped row leaving dct_type unused,
/// or in a field picture on the lines of its field.
fn place_prediction(
    frame: &mut Frame,
    structure: PictureStructure,
    mb_x: usize,
    mb_y: usize,
    prediction: &MacroblockPrediction,
) -> Result<(), VideoError> {
    let chroma_width = frame.chroma_width();
    for block in 0..4usize {
        place_luma(
            frame,
            structure,
            mb_x,
            mb_y,
            block,
            0,
            &NO_RESIDUAL,
            &prediction.y,
        )?;
    }
    place_chroma(
        &mut frame.cb,
        chroma_width,
        structure,
        mb_x,
        mb_y,
        &NO_RESIDUAL,
        &prediction.cb,
    )?;
    place_chroma(
        &mut frame.cr,
        chroma_width,
        structure,
        mb_x,
        mb_y,
        &NO_RESIDUAL,
        &prediction.cr,
    )
}

/// The frame line of picture line `line`: the line itself in a frame
/// picture, and in a field picture field line l, which is frame line 2 l
/// of the top field and 2 l + 1 of the bottom, 6.1.1.3's every other
/// line.
fn frame_line(structure: PictureStructure, line: usize) -> Option<usize> {
    match structure {
        PictureStructure::Frame => Some(line),
        PictureStructure::TopField => line.checked_mul(2),
        PictureStructure::BottomField => line.checked_mul(2)?.checked_add(1),
    }
}

/// Writes one luminance block into the frame, 6.1.3's placement by
/// Figures 6-13 and 6-14, and 7.6.8's reconstruction: the prediction of
/// 7.6.4 plus the block's coefficient data, saturated to 0 through 255.
/// `prediction` is the macroblock's 16 by 16 prediction, in the frame
/// organisation, and an intra macroblock's is all zero. In a field
/// picture the macroblock's lines are its field's, 6.1.3 placing them by
/// Figure 6-13, and each lands on its frame line by [`frame_line`].
#[allow(clippy::too_many_arguments)]
fn place_luma(
    frame: &mut Frame,
    structure: PictureStructure,
    mb_x: usize,
    mb_y: usize,
    block: usize,
    dct_type: u32,
    samples: &[i32; 64],
    prediction: &[u8; 256],
) -> Result<(), VideoError> {
    for line in 0..8usize {
        for column in 0..8usize {
            let (row_in_mb, column_in_mb) = match dct_type {
                // Figure 6-13, frame DCT: blocks 0 and 1 hold macroblock
                // rows 0 to 7 in order, blocks 2 and 3 rows 8 to 15.
                0 => match block {
                    0 | 1 => (line, column),
                    _ => (8 + line, column),
                },
                // Figure 6-14, field DCT: blocks 0 and 1 hold the top
                // field rows 0, 2 to 14 in order, blocks 2 and 3 the
                // bottom field rows 1, 3 to 15.
                _ => match block {
                    0 | 1 => (2 * line, column),
                    _ => (2 * line + 1, column),
                },
            };
            let column_in_mb = if block.is_multiple_of(2) {
                column_in_mb
            } else {
                column_in_mb + 8
            };
            let value = samples
                .get(line * 8 + column)
                .copied()
                .ok_or_else(|| refusal("a block sample outside the block"))?;
            let predicted = prediction
                .get(row_in_mb * 16 + column_in_mb)
                .copied()
                .ok_or_else(|| refusal("a prediction sample outside the macroblock"))?;
            let index = frame_line(structure, mb_y * 16 + row_in_mb)
                .and_then(|line| line.checked_mul(frame.width))
                .and_then(|row_start| row_start.checked_add(mb_x * 16 + column_in_mb));
            match index.and_then(|index| frame.y.get_mut(index)) {
                Some(slot) => *slot = saturating_sample(i32::from(predicted).saturating_add(value)),
                None => return Err(refusal("a luminance sample outside the frame")),
            }
        }
    }
    Ok(())
}

/// Writes one chrominance block into a chroma plane, 6.1.3's rule that
/// the 4:2:0 chrominance blocks are always in frame organisation, so the
/// block maps directly onto the plane at the macroblock's chroma corner.
/// `prediction` is the macroblock's 8 by 8 chrominance prediction, and an
/// intra macroblock's is all zero. In a field picture the block's lines
/// are the chrominance field's, each on its frame line by [`frame_line`].
fn place_chroma(
    plane: &mut [u8],
    chroma_width: usize,
    structure: PictureStructure,
    mb_x: usize,
    mb_y: usize,
    samples: &[i32; 64],
    prediction: &[u8; 64],
) -> Result<(), VideoError> {
    for line in 0..8usize {
        for column in 0..8usize {
            let value = samples
                .get(line * 8 + column)
                .copied()
                .ok_or_else(|| refusal("a block sample outside the block"))?;
            let predicted = prediction
                .get(line * 8 + column)
                .copied()
                .ok_or_else(|| refusal("a prediction sample outside the macroblock"))?;
            let index = frame_line(structure, mb_y * 8 + line)
                .and_then(|frame_row| frame_row.checked_mul(chroma_width))
                .and_then(|row_start| row_start.checked_add(mb_x * 8 + column));
            match index.and_then(|index| plane.get_mut(index)) {
                Some(slot) => *slot = saturating_sample(i32::from(predicted).saturating_add(value)),
                None => return Err(refusal("a chrominance sample outside the plane")),
            }
        }
    }
    Ok(())
}

/// 7.6.8's saturation of the reconstructed sample to 0 through 255. An
/// intra macroblock's prediction is zero, so this is the coefficient
/// data alone, as 7.6 requires.
fn saturating_sample(value: i32) -> u8 {
    // The clamp bounds the value, so the conversion cannot fail and the
    // fallback is unreachable.
    u8::try_from(value.clamp(0, 255)).unwrap_or(255)
}

#[cfg(test)]
mod tests {
    //! The chroma matrix loads of 6.2.3.2 under 4:2:2, which the public
    //! entry point cannot reach while this slice refuses 4:2:2 at
    //! check_sequence, so they are driven through the extension parser,
    //! and Table 7-9's predictor updates row by row, each row's copy
    //! checked directly beside the picture-level fixtures in
    //! `tests/mpeg2_picture.rs` that observe them through later vectors.

    use super::*;

    /// Table 7-9, printed p. 75, one case per row the update applies:
    /// PMV[1][s][1:0] = PMV[0][s][1:0] for each direction a Frame-based
    /// macroblock codes, the intra row with concealment vectors counting
    /// as forward, PMV[1][0] = PMV[0][0] for Dual prime, and no update
    /// for Field-based. PMV[0] starts at forward (3, -5) and backward
    /// (7, 9) and PMV[1] at the distinct (-1, -2) and (-3, -4), so each
    /// copied or kept entry is told apart. The reset rows, footnotes b
    /// and c, are 7.6.3.4's and outside this function.
    #[test]
    fn other_predictors_follow_table_7_9() {
        let start = [[[3, -5], [7, 9]], [[-1, -2], [-3, -4]]];
        let rows = [
            // Frame-based, forward 1, backward 0.
            (MotionType::FrameBased, true, false, [[3, -5], [-3, -4]]),
            // Frame-based, forward 0, backward 1.
            (MotionType::FrameBased, false, true, [[-1, -2], [7, 9]]),
            // Frame-based, forward 1, backward 1.
            (MotionType::FrameBased, true, true, [[3, -5], [7, 9]]),
            // Frame-based intra with concealment vectors, which the
            // caller passes as forward, footnote b's other case.
            (MotionType::FrameBased, true, false, [[3, -5], [-3, -4]]),
            // Dual prime, forward 1, backward 0.
            (MotionType::DualPrime, true, false, [[3, -5], [-3, -4]]),
            // Field-based, forward 1, backward 1: none.
            (MotionType::FieldBased, true, true, [[-1, -2], [-3, -4]]),
            // Field-based, forward 1, backward 0: none.
            (MotionType::FieldBased, true, false, [[-1, -2], [-3, -4]]),
            // Field-based, forward 0, backward 1: none.
            (MotionType::FieldBased, false, true, [[-1, -2], [-3, -4]]),
        ];
        for (index, (motion_type, forward, backward, second)) in rows.into_iter().enumerate() {
            let mut predictors = start;
            update_other_predictors(
                PictureStructure::Frame,
                motion_type,
                forward,
                backward,
                &mut predictors,
            );
            assert_eq!(predictors[0], start[0], "row {index} leaves PMV[0] alone");
            assert_eq!(
                predictors[1], second,
                "row {index} sets PMV[1] per Table 7-9"
            );
        }
    }

    /// Table 7-10, printed p. 76, the field picture rows, one case per row
    /// the update applies: PMV[1][s][1:0] = PMV[0][s][1:0] for each
    /// direction a Field-based macroblock codes, the intra row with
    /// concealment vectors counting as forward, PMV[1][0] = PMV[0][0] for
    /// Dual prime, and no update for 16x8 MC. The starting predictors are
    /// those of `other_predictors_follow_table_7_9`. A decoder that read a
    /// field picture's Field-based row as a frame picture's, which updates
    /// none, would keep PMV[1] at (-1, -2) and (-3, -4) in the first three
    /// rows.
    #[test]
    fn other_predictors_follow_table_7_10() {
        let start = [[[3, -5], [7, 9]], [[-1, -2], [-3, -4]]];
        let rows = [
            // Field-based, forward 1, backward 0.
            (MotionType::FieldBased, true, false, [[3, -5], [-3, -4]]),
            // Field-based, forward 0, backward 1.
            (MotionType::FieldBased, false, true, [[-1, -2], [7, 9]]),
            // Field-based, forward 1, backward 1.
            (MotionType::FieldBased, true, true, [[3, -5], [7, 9]]),
            // 16x8 MC, forward 1, backward 1: none.
            (MotionType::SixteenByEight, true, true, [[-1, -2], [-3, -4]]),
            // 16x8 MC, forward 1, backward 0: none.
            (
                MotionType::SixteenByEight,
                true,
                false,
                [[-1, -2], [-3, -4]],
            ),
            // 16x8 MC, forward 0, backward 1: none.
            (
                MotionType::SixteenByEight,
                false,
                true,
                [[-1, -2], [-3, -4]],
            ),
            // Dual prime, forward 1, backward 0.
            (MotionType::DualPrime, true, false, [[3, -5], [-3, -4]]),
        ];
        for structure in [PictureStructure::TopField, PictureStructure::BottomField] {
            for (index, (motion_type, forward, backward, second)) in rows.into_iter().enumerate() {
                let mut predictors = start;
                update_other_predictors(structure, motion_type, forward, backward, &mut predictors);
                assert_eq!(predictors[0], start[0], "row {index} leaves PMV[0] alone");
                assert_eq!(
                    predictors[1], second,
                    "row {index} sets PMV[1] per Table 7-10"
                );
            }
        }
    }

    /// Packs a bit string of 0 and 1, spaces ignored, most significant bit
    /// first, zero padded to a byte.
    fn packed(pattern: &str) -> Vec<u8> {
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

    fn params() -> PictureParams {
        PictureParams {
            f_code: [[15; 2]; 2],
            intra_dc_precision: 0,
            top_field_first: false,
            frame_pred_frame_dct: true,
            concealment_motion_vectors: false,
            q_scale_type: false,
            intra_vlc_format: false,
            alternate_scan: false,
            structure: PictureStructure::Frame,
            intra_matrix: DEFAULT_INTRA_WEIGHTS,
            non_intra_matrix: DEFAULT_NON_INTRA_WEIGHTS,
            chroma_intra_matrix: DEFAULT_INTRA_WEIGHTS,
            chroma_non_intra_matrix: DEFAULT_NON_INTRA_WEIGHTS,
        }
    }

    /// A download whose first entry is `first` and whose every other
    /// entry is `rest`, the bit string of 64 uimsbf8 entries.
    fn download(first: u8, rest: u8) -> String {
        let mut bits = format!("{first:08b}");
        for _ in 1..64 {
            bits.push_str(&format!(" {rest:08b}"));
        }
        bits
    }

    fn sequence_422() -> SequenceParams {
        SequenceParams {
            horizontal_size: 16,
            vertical_size: 16,
            chroma_format: ChromaFormat::Chroma422,
            progressive: true,
            scalable: false,
            // The level is not reached: the 4:2:2 refusal comes first.
            level: Level::High,
        }
    }

    /// 6.3.11, printed p. 52: with 4:2:2 data a downloaded intra matrix
    /// serves the luminance and the chrominance intra matrix, "However,
    /// the chrominance intra matrix may subsequently be loaded with a
    /// different matrix", and the same for non intra. One extension loads
    /// intra 8 then 20s, non intra 30s, chroma intra 8 then 40s and chroma
    /// non intra 50s, so each matrix ends with its own load. A second
    /// extension loads only intra 8 then 24s and non intra 34s, and both
    /// chroma matrices follow them.
    #[test]
    fn chroma_matrices_follow_luma_downloads_and_take_their_own_reload() -> Result<(), VideoError> {
        let all_four = format!(
            "0011 1 {} 1 {} 1 {} 1 {}",
            download(8, 20),
            download(30, 30),
            download(8, 40),
            download(50, 50)
        );
        let picture: Vec<u8> = [
            [0x00, 0x00, 0x01, 0xB5].as_slice(),
            &packed(&all_four),
            &[0x00, 0x00, 0x01, 0x01],
        ]
        .concat();
        let mut loaded = params();
        let position = parse_extensions_and_user_data(&picture, 0, &sequence_422(), &mut loaded)?;
        assert_eq!(position, picture.len() - 4, "the slice start code follows");
        let expect = |matrix: &[i32; 64], first: i32, rest: i32, name: &str| {
            for (index, &weight) in matrix.iter().enumerate() {
                let expected = if index == 0 { first } else { rest };
                assert_eq!(weight, expected, "{name} raster position {index}");
            }
        };
        expect(&loaded.intra_matrix, 8, 20, "intra");
        expect(&loaded.non_intra_matrix, 30, 30, "non intra");
        expect(&loaded.chroma_intra_matrix, 8, 40, "chroma intra reloaded");
        expect(
            &loaded.chroma_non_intra_matrix,
            50,
            50,
            "chroma non intra reloaded",
        );

        let luma_only = format!("0011 1 {} 1 {} 0 0", download(8, 24), download(34, 34));
        let picture: Vec<u8> = [
            [0x00, 0x00, 0x01, 0xB5].as_slice(),
            &packed(&luma_only),
            &[0x00, 0x00, 0x01, 0x01],
        ]
        .concat();
        parse_extensions_and_user_data(&picture, 0, &sequence_422(), &mut loaded)?;
        expect(&loaded.intra_matrix, 8, 24, "intra");
        expect(
            &loaded.chroma_intra_matrix,
            8,
            24,
            "chroma intra follows intra",
        );
        expect(&loaded.non_intra_matrix, 34, 34, "non intra");
        expect(
            &loaded.chroma_non_intra_matrix,
            34,
            34,
            "chroma non intra follows non intra",
        );
        Ok(())
    }
}
