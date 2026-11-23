#!/usr/bin/env python3
"""Crafts the HEVC fixtures of the bridge part's review rounds.

hevc_eos_cra.h265 is the R16 stream: an IDR group, an end of sequence NAL
unit, and a CRA group whose leading pictures are RASL, so the CRA carries
NoRaslOutputFlag 1, H.265 8.1.3, and its RASL pictures are dropped in every
decode. hevc_flag1.h265 is the R18 stream: three groups of four, the second
group's IDR carrying no_output_of_prior_pics_flag 1 in its slice header,
7.3.6.1, and the third group opening with an end of sequence NAL unit and a
CRA, which C.5.2.2 makes NoOutputOfPriorPicsFlag 1. hevc_flag1.mp4 wraps the
same twelve pictures for the MP4 path, so the hvcC scan and the sample walk
mark exactly what the Annex B source marks.

hevc_cra_flag1.h265 and hevc_cra_flag1.mp4 are the pass 7 D1 stream: an IDR
group and a mid-stream CRA group, the CRA's own slice header carrying
no_output_of_prior_pics_flag 1 with no end of sequence NAL unit before it,
so its row is unmarked and its RASL picture plans from the IDR.
hevc_first_cra.mp4 is the pass 7 D2 first row, a CRA picture first in the
bitstream, hevc_flag1_inband.mp4 is the pass 7 R19 form of the flag 1
pictures, an hev1 entry whose record carries no arrays and whose parameter
sets travel in the samples, hevc_sets_on_delta.mp4 is the S3 form, whose
first IRAP sample carries the PPS 0 its own picture uses and whose delta
sample carries the distinct PPS 1 that the later IRAP samples reference,
and hevc_truncated_fourth_array.mp4 and hevc_truncated_fourth_length.mp4
are the pass 9 D1 forms, records whose fourth declared array is cut off
after the three valid ones.

All streams are 64 by 64 Main profile with log2_max_pic_order_cnt_lsb 8 and
an output-eligible reorder of one, which the SPS signals at
sps_max_num_reorder_pics. The raw table permutation of hevc_eos_cra.h265
inverts by two, its CRA group's two RASL pictures carrying PicOutputFlag
zero under H.265 8.1.3, so the output-eligible depth the SPS names is one
and the fixture is conforming as it stands. The VPS, SPS and PPS repeat
before every IRAP sample of the description-less byte streams, so a decode
may start at any group of those. Run from this directory, and the files
land beside this script:

    python3 craft_hevc.py

Every NAL unit is hand-written from Rec. ITU-T H.265 (07/2024) 7.3.2.1,
7.3.2.2.1, 7.3.2.3.1 and 7.3.6.1.
"""

OUT_EOS = "hevc_eos_cra.h265"
OUT_FLAG1 = "hevc_flag1.h265"
OUT_MP4 = "hevc_flag1.mp4"
OUT_INBAND_MP4 = "hevc_flag1_inband.mp4"
OUT_CRA_FLAG1 = "hevc_cra_flag1.h265"
OUT_CRA_FLAG1_MP4 = "hevc_cra_flag1.mp4"
OUT_FIRST_CRA_MP4 = "hevc_first_cra.mp4"
OUT_DELTA_SETS_MP4 = "hevc_sets_on_delta.mp4"
OUT_TRUNCATED_ARRAY_MP4 = "hevc_truncated_fourth_array.mp4"
OUT_TRUNCATED_LENGTH_MP4 = "hevc_truncated_fourth_length.mp4"

# nal_unit_type values, Table 7-1.
IDR_W_RADL = 19
CRA = 21
TRAIL_R = 1
RASL_N = 8
RASL_R = 9
EOS = 36
VPS = 32
SPS = 33
PPS = 34

# log2_max_pic_order_cnt_lsb is 4 plus 4, so every count is 8 bits.
LSB_BITS = 8


class Bits:
    """A big endian bit writer with the 7.2 exp-Golomb forms and the
    emulation prevention of 7.4.1.1."""

    def __init__(self):
        self.bits = []

    def u(self, n, v):
        for i in range(n - 1, -1, -1):
            self.bits.append((v >> i) & 1)

    def ue(self, v):
        v += 1
        n = v.bit_length()
        self.u(n - 1, 0)
        self.u(n, v)

    def se(self, v):
        self.ue(2 * v - 1 if v > 0 else -2 * v)

    def flag(self, v):
        self.u(1, 1 if v else 0)

    def align(self):
        """byte_alignment( ) of 7.3.2.12: a 1, then zeros to the byte."""
        self.bits.append(1)
        while len(self.bits) % 8:
            self.bits.append(0)

    def nal(self, header):
        bits = self.bits + [1]
        while len(bits) % 8:
            bits.append(0)
        raw = bytearray()
        for i in range(0, len(bits), 8):
            byte = 0
            for bit in bits[i : i + 8]:
                byte = (byte << 1) | bit
            raw.append(byte)
        out = bytearray(header)
        zeros = 0
        for byte in raw:
            if zeros >= 2 and byte <= 3:
                out.append(3)
                zeros = 0
            out.append(byte)
            zeros = zeros + 1 if byte == 0 else 0
        return bytes(out)


def profile_tier_level(w):
    """7.3.3 for general profile_tier_level(1, 0): Main profile, level 9.3,
    progressive, non packed, frame only."""
    w.u(2, 0)  # general_profile_space
    w.flag(0)  # general_tier_flag
    w.u(5, 1)  # general_profile_idc, Main
    w.u(32, 0x6000_0000)  # general_profile_compatibility_flag
    w.u(4, 0b1001)  # progressive, interlaced, non packed, frame only
    w.u(44, 0)  # general_reserved_zero_44bits
    w.u(8, 93)  # general_level_idc


def vps():
    """7.3.2.1 with vps_max_sub_layers_minus1 0."""
    w = Bits()
    w.u(4, 0)  # vps_video_parameter_set_id
    w.u(1, 1)  # vps_base_layer_internal_flag
    w.u(1, 1)  # vps_base_layer_available_flag
    w.u(6, 0)  # vps_max_layers_minus1
    w.u(3, 0)  # vps_max_sub_layers_minus1
    w.u(1, 1)  # vps_temporal_id_nesting_flag
    w.u(16, 0xFFFF)  # vps_reserved_0xffff_16bits
    profile_tier_level(w)
    w.flag(1)  # vps_sub_layer_ordering_info_present_flag
    w.ue(4)  # vps_max_dec_pic_buffering_minus1
    w.ue(1)  # vps_max_num_reorder_pics
    w.ue(0)  # vps_max_latency_increase_plus1
    w.u(6, 0)  # vps_max_layer_id
    w.ue(0)  # vps_num_layer_sets_minus1
    w.flag(0)  # vps_timing_info_present_flag
    w.flag(0)  # vps_extension_flag
    return w.nal([(VPS << 1) & 0x7E, 0x01])


def sps():
    """7.3.2.2.1, Main profile, 64 by 64, CTB 32, log2_max_pic_order_cnt_lsb
    8, sps_max_num_reorder_pics 1, the stream's own measured reorder."""
    w = Bits()
    w.u(4, 0)  # sps_video_parameter_set_id
    w.u(3, 0)  # sps_max_sub_layers_minus1
    w.flag(1)  # sps_temporal_id_nesting_flag
    profile_tier_level(w)
    w.ue(0)  # sps_seq_parameter_set_id
    w.ue(1)  # chroma_format_idc, 4:2:0
    w.ue(64)  # pic_width_in_luma_samples
    w.ue(64)  # pic_height_in_luma_samples
    w.flag(0)  # conformance_window_flag
    w.ue(0)  # bit_depth_luma_minus8
    w.ue(0)  # bit_depth_chroma_minus8
    w.ue(4)  # log2_max_pic_order_cnt_lsb_minus4
    w.flag(1)  # sps_sub_layer_ordering_info_present_flag
    w.ue(4)  # sps_max_dec_pic_buffering_minus1
    w.ue(1)  # sps_max_num_reorder_pics, the stream's own reorder
    w.ue(0)  # sps_max_latency_increase_plus1
    w.ue(0)  # log2_min_luma_coding_block_size_minus3, 8
    w.ue(2)  # log2_diff_max_min_luma_coding_block_size, CTB 32
    w.ue(0)  # log2_min_luma_transform_block_size_minus2, 4
    w.ue(3)  # log2_diff_max_min_luma_transform_block_size, 32
    w.ue(0)  # max_transform_hierarchy_depth_inter
    w.ue(0)  # max_transform_hierarchy_depth_intra
    w.flag(0)  # scaling_list_enabled_flag
    w.flag(0)  # amp_enabled_flag
    w.flag(0)  # sample_adaptive_offset_enabled_flag
    w.flag(0)  # pcm_enabled_flag
    w.ue(1)  # num_short_term_ref_pic_sets
    w.ue(1)  # num_negative_pics of set 0
    w.ue(0)  # num_positive_pics of set 0
    w.ue(0)  # delta_poc_s0_minus1 of set 0's picture
    w.flag(1)  # used_by_curr_pic_s0_flag
    w.flag(0)  # long_term_ref_pics_present_flag
    w.flag(0)  # sps_temporal_mvp_enabled_flag
    w.flag(0)  # strong_intra_smoothing_enabled_flag
    w.flag(0)  # vui_parameters_present_flag
    w.flag(0)  # sps_extension_present_flag
    return w.nal([(SPS << 1) & 0x7E, 0x01])


def pps(pps_id=0):
    """7.3.2.3.1, one slice group, no extra slice header bits."""
    w = Bits()
    w.ue(pps_id)  # pps_pic_parameter_set_id
    w.ue(0)  # pps_seq_parameter_set_id
    w.flag(0)  # dependent_slice_segments_enabled_flag
    w.flag(0)  # output_flag_present_flag
    w.u(3, 0)  # num_extra_slice_header_bits
    w.flag(0)  # sign_data_hiding_enabled_flag
    w.flag(0)  # cabac_init_present_flag
    w.ue(0)  # num_ref_idx_l0_default_active_minus1
    w.ue(0)  # num_ref_idx_l1_default_active_minus1
    w.se(0)  # init_qp_minus26
    w.flag(0)  # constrained_intra_pred_flag
    w.flag(0)  # transform_skip_enabled_flag
    w.flag(0)  # cu_qp_delta_enabled_flag
    w.se(0)  # pps_cb_qp_offset
    w.se(0)  # pps_cr_qp_offset
    w.flag(0)  # pps_slice_chroma_qp_offsets_present_flag
    w.flag(0)  # weighted_pred_flag
    w.flag(0)  # weighted_bipred_flag
    w.flag(0)  # transquant_bypass_enabled_flag
    w.flag(0)  # tiles_enabled_flag
    w.flag(0)  # entropy_coding_sync_enabled_flag
    w.flag(0)  # pps_loop_filter_across_slices_enabled_flag
    w.flag(0)  # deblocking_filter_control_present_flag
    w.flag(0)  # pps_scaling_list_data_present_flag
    w.flag(0)  # lists_modification_present_flag
    w.ue(0)  # log2_parallel_merge_level_minus2
    w.flag(0)  # slice_segment_header_extension_present_flag
    w.flag(0)  # pps_extension_present_flag
    return w.nal([(PPS << 1) & 0x7E, 0x01])


def slice_segment(kind, lsb, no_output=False, pps_id=0):
    """7.3.6.1, the first and only slice segment of one picture. An IRAP
    picture carries no_output_of_prior_pics_flag after
    first_slice_segment_in_pic_flag. A non IDR picture carries its
    slice_pic_order_cnt_lsb and, when it is an IRAP one, the empty
    st_ref_pic_set of 7.4.7.1's NumPicTotalCurr 0."""
    irap = 16 <= kind <= 23
    idr = kind in (IDR_W_RADL, 20)
    w = Bits()
    w.flag(1)  # first_slice_segment_in_pic_flag
    if irap:
        w.flag(1 if no_output else 0)  # no_output_of_prior_pics_flag
    w.ue(pps_id)  # slice_pic_parameter_set_id
    w.ue(2 if irap else 1)  # slice_type, I for an IRAP picture, P otherwise
    if not idr:
        w.u(LSB_BITS, lsb)  # slice_pic_order_cnt_lsb
        if irap:
            # short_term_ref_pic_set_sps_flag 0 and st_ref_pic_set(
            # num_short_term_ref_pic_sets ): an inter_ref_pic_set_prediction
            # flag of 0 and no pictures, since NumPicTotalCurr is 0 for an
            # IRAP picture, 7.4.7.1.
            w.flag(0)  # short_term_ref_pic_set_sps_flag
            w.flag(0)  # inter_ref_pic_set_prediction_flag
            w.ue(0)  # num_negative_pics
            w.ue(0)  # num_positive_pics
        else:
            w.flag(1)  # short_term_ref_pic_set_sps_flag, the SPS's one set
    if not irap:
        w.flag(0)  # num_ref_idx_active_override_flag
        w.ue(0)  # five_minus_max_num_merge_cand
    w.se(0)  # slice_qp_delta
    w.align()  # byte_alignment( ), 7.3.2.12
    w.u(8, 0x55)  # one byte of slice data
    return w.nal([(kind << 1) & 0x7E, 0x01])


def eos():
    """The end of sequence NAL unit of 7.4.2.4, which has no payload."""
    return bytes([0x48, 0x01])


def annex_b(units):
    return b"".join(b"\x00\x00\x00\x01" + unit for unit in units)


def box(kind, payload):
    return (len(payload) + 8).to_bytes(4, "big") + kind + payload


def full_box(kind, payload):
    return box(kind, b"\x00\x00\x00\x00" + payload)


def array_payload(units):
    """The array entries of 8.3.3.1: one byte per array with NAL_unit_type
    in its low six bits, a 16-bit count of one and each unit behind a
    16-bit length."""
    return b"".join(
        bytes([0x80 | kind]) + (1).to_bytes(2, "big") + len(unit).to_bytes(2, "big") + unit
        for kind, unit in units
    )


def hvcc():
    """An HEVCDecoderConfigurationRecord, ISO/IEC 14496-15 8.3.3.1, whose
    general fields copy the SPS's profile_tier_level and whose three arrays
    carry the VPS, the SPS and the PPS, each behind a 16-bit length."""
    return hvc_record(3, array_payload([(VPS, vps()), (SPS, sps()), (PPS, pps())]))


def hvcc_truncated_fourth_array():
    """The pass 9 D1 body form: the three valid arrays of hvcc() and then a
    fourth declared array whose count is one and whose 16-bit length
    declares eight bytes the record does not hold, so a walk that returns
    at the SPS the second array found never reads the tail. ISO/IEC
    14496-15 8.3.3.1."""
    payload = array_payload([(VPS, vps()), (SPS, sps()), (PPS, pps())])
    payload += bytes([0x80 | PPS]) + (1).to_bytes(2, "big")
    payload += (8).to_bytes(2, "big") + b"\x68\x03"
    return hvc_record(4, payload)


def hvcc_truncated_fourth_length():
    """The pass 9 D1 length form: the three valid arrays and then a fourth
    declared array whose 16-bit length field is itself cut off, the record
    ending one byte into it."""
    payload = array_payload([(VPS, vps()), (SPS, sps()), (PPS, pps())])
    payload += bytes([0x80 | PPS]) + (1).to_bytes(2, "big") + bytes([0x00])
    return hvc_record(4, payload)


def hvcc_inband():
    """The same record with no arrays at all, the hev1 entry's in band
    form: the parameter sets travel in the samples, so the record names the
    length size and the profile and nothing else."""
    return hvc_record(0, b"")


def hvc_record(arrays, payload):
    """The fixed fields of an HEVCDecoderConfigurationRecord, ISO/IEC
    14496-15 8.3.3.1, then `arrays` array entries of NAL units."""
    body = bytes([1])  # configurationVersion
    body += bytes([0x01])  # profile_space 0, tier 0, profile_idc 1, Main
    body += (0x6000_0000).to_bytes(4, "big")  # compatibility flags
    body += bytes([0x90, 0, 0, 0, 0, 0])  # progressive, frame only
    body += bytes([93])  # general_level_idc
    body += (0xF000).to_bytes(2, "big")  # min_spatial_segmentation_idc 0
    body += bytes([0xFC])  # parallelismType 0
    body += bytes([0xFD])  # chroma_format_idc 1, 4:2:0
    body += bytes([0xF8, 0xF8])  # bit depths of 8
    body += (0).to_bytes(2, "big")  # avgFrameRate, unspecified
    # constantFrameRate 0, numTemporalLayers 1, temporalIdNested 1,
    # lengthSizeMinusOne 3, four byte lengths. The stream carries one
    # temporal layer, the SPS's sps_max_sub_layers_minus1 of 0.
    body += bytes([0x0F])
    body += bytes([arrays])  # numOfArrays
    return body + payload


def flag1_samples():
    """The twelve flag 1 pictures, one access unit per sample, with the
    parameter sets before each IRAP sample's own and the end of sequence
    NAL unit riding the CRA sample, so the demuxer's hvcC scan reads each
    IRAP's flag from its slice header and the sample walk reads the end of
    sequence fact."""
    samples = []
    for group in range(2):
        samples.append(
            [vps(), sps(), pps(), slice_segment(IDR_W_RADL, 0, no_output=(group == 1))]
        )
        samples.append([slice_segment(TRAIL_R, 4)])
        samples.append([slice_segment(TRAIL_R, 2)])
        samples.append([slice_segment(TRAIL_R, 6)])
    samples.append([eos(), vps(), sps(), pps(), slice_segment(CRA, 0)])
    samples.append([slice_segment(TRAIL_R, 4)])
    samples.append([slice_segment(TRAIL_R, 2)])
    samples.append([slice_segment(TRAIL_R, 6)])
    return samples


def cra_flag1_samples():
    """The D1 pictures, one access unit per sample: an IDR group of four and
    a mid-stream CRA group whose CRA carries its own flag 1 and whose
    leading picture is one RASL, at lsb 9, 10, 12 and 14, so none repeats a
    group one picture order count and the CRA group reorders by one, its
    SPS's own sps_max_num_reorder_pics, 7.4.3.2.1."""
    return [
        [vps(), sps(), pps(), slice_segment(IDR_W_RADL, 0)],
        [slice_segment(TRAIL_R, 4)],
        [slice_segment(TRAIL_R, 2)],
        [slice_segment(TRAIL_R, 6)],
        [vps(), sps(), pps(), slice_segment(CRA, 10, no_output=True)],
        [slice_segment(RASL_R, 9)],
        [slice_segment(TRAIL_R, 12)],
        [slice_segment(TRAIL_R, 14)],
    ]


def first_cra_samples():
    """The D2 first row, one access unit per sample: a CRA picture first in
    the bitstream and its group of trailing pictures, at lsb 0, 4, 2 and
    6."""
    return [
        [vps(), sps(), pps(), slice_segment(CRA, 0)],
        [slice_segment(TRAIL_R, 4)],
        [slice_segment(TRAIL_R, 2)],
        [slice_segment(TRAIL_R, 6)],
    ]


def write_mp4(path, entry, record, samples, offsets=None):
    """Writes one access unit per sample as an MP4, the sample entry type
    `entry` carrying the decoder record `record`. The boxes are the sample
    table the demuxer reads, no others. Without `offsets` there are no
    composition offsets, so the presentation order is the decode order.
    With them, one version 1 signed offset in 512 ticks per sample in
    decode order, the composition time each POC order rank gives."""
    lengths = [sum(4 + len(unit) for unit in sample) for sample in samples]
    count = len(samples)

    def length_prefixed(unit):
        return len(unit).to_bytes(4, "big") + unit

    mdat_payload = b"".join(b"".join(length_prefixed(u) for u in sample) for sample in samples)
    entry_body = bytes(78) + box(b"hvcC", record)
    stsd = full_box(b"stsd", (1).to_bytes(4, "big") + box(entry, entry_body))
    stts = full_box(b"stts", (1).to_bytes(4, "big") + count.to_bytes(4, "big") + (512).to_bytes(4, "big"))
    tables = [stts]
    if offsets is not None:
        # Version 1, whose offsets are signed, one run of one per sample.
        body = b"\x01\x00\x00\x00" + count.to_bytes(4, "big")
        body += b"".join(
            (1).to_bytes(4, "big") + (offset & 0xFFFF_FFFF).to_bytes(4, "big")
            for offset in offsets
        )
        tables.append(box(b"ctts", body))
    stsz_body = (0).to_bytes(4, "big") + count.to_bytes(4, "big")
    stsz_body += b"".join(length.to_bytes(4, "big") for length in lengths)
    stsz = full_box(b"stsz", stsz_body)
    tables.append(stsz)
    stsc = full_box(b"stsc", (1).to_bytes(4, "big") + (1).to_bytes(4, "big") + count.to_bytes(4, "big") + (1).to_bytes(4, "big"))
    tables.append(stsc)

    def stco(offset):
        return full_box(b"stco", (1).to_bytes(4, "big") + offset.to_bytes(4, "big"))

    mdhd = full_box(b"mdhd", bytes(8) + (12800).to_bytes(4, "big") + (count * 512).to_bytes(4, "big") + bytes(4))
    hdlr = full_box(b"hdlr", bytes(4) + b"vide" + bytes(12))
    build_tree = lambda offset: box(b"moov", box(b"trak", box(b"mdia", mdhd + hdlr + box(b"minf", box(b"stbl", stsd + b"".join(tables) + stco(offset))))))
    mdat_at = len(build_tree(0)) + 8
    out = build_tree(mdat_at)
    out += (8 + len(mdat_payload)).to_bytes(4, "big") + b"mdat" + mdat_payload
    with open(path, "wb") as handle:
        handle.write(out)
    print(f"wrote {path}")


def build_flag1_mp4():
    """The flag 1 pictures with the parameter sets in the record's arrays,
    the hvc1 entry's out of band form."""
    write_mp4(OUT_MP4, b"hvc1", hvcc(), flag1_samples())


def build_flag1_inband_mp4():
    """The same pictures with an hev1 entry and a record with no arrays,
    the in band form, R19: the samples' own parameter sets are all there
    is, so the hvcC scan and the configuration read them there."""
    write_mp4(OUT_INBAND_MP4, b"hev1", hvcc_inband(), flag1_samples())


def build_cra_flag1_mp4():
    """The D1 pictures as an MP4 with the parameter sets in the record's
    arrays and composition offsets matching the POC order, so the
    presentation order is the stream's own. The hvcC scan reads the
    mid-stream CRA's slice header and its header bit marks nothing. The
    decode positions 0 to 7 carry the POC ranks 0, 2, 1, 3, 5, 4, 6 and 7,
    so the composition offsets are 0, 512, -512, 0, 512, -512, 0 and 0
    ticks."""
    write_mp4(
        OUT_CRA_FLAG1_MP4,
        b"hvc1",
        hvcc(),
        cra_flag1_samples(),
        offsets=[0, 512, -512, 0, 512, -512, 0, 0],
    )


def build_sets_on_delta_mp4():
    """S3, the pass 9 S1 form: the delta sample after the first IRAP carries
    the distinct PPS 1, which the second and third groups' IRAP samples
    reference, so a set no start sample carried is still all a later IRAP
    has. The hev1 record carries no arrays, the first sample carries the
    VPS, the SPS and the PPS 0 its own picture uses, and the delta
    sample's PPS 1 is what the later IRAPs need, so every referenced
    parameter set is available before first use and a walk reading sets
    only at random access starts still misses it."""
    samples = [
        [vps(), sps(), pps(0), slice_segment(IDR_W_RADL, 0)],
        [pps(1), slice_segment(TRAIL_R, 4)],
        [slice_segment(TRAIL_R, 2)],
        [slice_segment(TRAIL_R, 6)],
        [slice_segment(IDR_W_RADL, 0, no_output=True, pps_id=1)],
        [slice_segment(TRAIL_R, 4)],
        [slice_segment(TRAIL_R, 2)],
        [slice_segment(TRAIL_R, 6)],
        [slice_segment(IDR_W_RADL, 0, no_output=False, pps_id=1)],
        [slice_segment(TRAIL_R, 4)],
        [slice_segment(TRAIL_R, 2)],
        [slice_segment(TRAIL_R, 6)],
    ]
    write_mp4(OUT_DELTA_SETS_MP4, b"hev1", hvcc_inband(), samples)


def build_first_cra_mp4():
    """The D2 first row as an MP4, a CRA picture first in the bitstream."""
    write_mp4(OUT_FIRST_CRA_MP4, b"hvc1", hvcc(), first_cra_samples())


def build_eos_cra():
    """The R16 stream: an IDR group of four, an end of sequence NAL unit,
    and a CRA group whose leading pictures are RASL. The decode order is
    IDR, P, P, P, CRA, RASL, RASL, P, P, with the CRA's group carrying
    lsb 6 to 10, so the RASL pictures display before their CRA."""
    units = [vps(), sps(), pps()]
    units.append(slice_segment(IDR_W_RADL, 0))
    units.append(slice_segment(TRAIL_R, 4))
    units.append(slice_segment(TRAIL_R, 2))
    units.append(slice_segment(TRAIL_R, 6))
    units.append(eos())
    units.append(vps())
    units.append(sps())
    units.append(pps())
    units.append(slice_segment(CRA, 8))
    units.append(slice_segment(RASL_R, 7))
    units.append(slice_segment(RASL_N, 6))
    units.append(slice_segment(TRAIL_R, 10))
    units.append(slice_segment(TRAIL_R, 9))
    with open(OUT_EOS, "wb") as out:
        out.write(annex_b(units))
    print(f"wrote {OUT_EOS}")


def build_flag1():
    """The R18 stream: three groups of four with the decode order IRAP, P,
    P, P and composition order IRAP, P, P, P at lsb 0, 2, 4 and 6, so the
    group reorders by one. The second group's IDR carries
    no_output_of_prior_pics_flag 1, 7.3.6.1, and the third group opens with
    an end of sequence NAL unit and a CRA, which C.5.2.2 makes
    NoOutputOfPriorPicsFlag 1."""
    units = [vps(), sps(), pps()]
    units.append(slice_segment(IDR_W_RADL, 0, no_output=False))
    units.append(slice_segment(TRAIL_R, 4))
    units.append(slice_segment(TRAIL_R, 2))
    units.append(slice_segment(TRAIL_R, 6))
    units.append(vps())
    units.append(sps())
    units.append(pps())
    units.append(slice_segment(IDR_W_RADL, 0, no_output=True))
    units.append(slice_segment(TRAIL_R, 4))
    units.append(slice_segment(TRAIL_R, 2))
    units.append(slice_segment(TRAIL_R, 6))
    units.append(eos())
    units.append(vps())
    units.append(sps())
    units.append(pps())
    units.append(slice_segment(CRA, 0))
    units.append(slice_segment(TRAIL_R, 4))
    units.append(slice_segment(TRAIL_R, 2))
    units.append(slice_segment(TRAIL_R, 6))
    with open(OUT_FLAG1, "wb") as out:
        out.write(annex_b(units))
    print(f"wrote {OUT_FLAG1}")


def build_cra_flag1():
    """The D1 stream: an IDR group of four and a mid-stream CRA group whose
    CRA carries no_output_of_prior_pics_flag 1 in its slice header with no
    end of sequence NAL unit before it. The CRA is neither the stream's
    first picture nor one after an end of sequence, so it has
    NoRaslOutputFlag 0, 8.1.3, and C.5.2.2 derives its
    NoOutputOfPriorPicsFlag 0, 7.4.7.1 giving the header bit its meaning
    for an IDR or BLA only. The decode order is IDR, P, P, P, CRA, RASL,
    P, P with the CRA's group carrying lsb 9, 10, 12 and 14, so the RASL
    picture displays before its CRA and the group reorders by one, the
    SPS's own sps_max_num_reorder_pics."""
    units = [vps(), sps(), pps()]
    units.append(slice_segment(IDR_W_RADL, 0))
    units.append(slice_segment(TRAIL_R, 4))
    units.append(slice_segment(TRAIL_R, 2))
    units.append(slice_segment(TRAIL_R, 6))
    units.append(vps())
    units.append(sps())
    units.append(pps())
    units.append(slice_segment(CRA, 10, no_output=True))
    units.append(slice_segment(RASL_R, 9))
    units.append(slice_segment(TRAIL_R, 12))
    units.append(slice_segment(TRAIL_R, 14))
    with open(OUT_CRA_FLAG1, "wb") as out:
        out.write(annex_b(units))
    print(f"wrote {OUT_CRA_FLAG1}")


build_eos_cra()
build_flag1()
build_flag1_mp4()
build_flag1_inband_mp4()
build_cra_flag1()
build_cra_flag1_mp4()
build_first_cra_mp4()
build_sets_on_delta_mp4()
write_mp4(OUT_TRUNCATED_ARRAY_MP4, b"hvc1", hvcc_truncated_fourth_array(), flag1_samples())
write_mp4(OUT_TRUNCATED_LENGTH_MP4, b"hvc1", hvcc_truncated_fourth_length(), flag1_samples())
