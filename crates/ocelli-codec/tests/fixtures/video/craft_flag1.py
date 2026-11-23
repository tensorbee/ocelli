#!/usr/bin/env python3
"""Crafts the flag 1 fixture, h264_flag1.h264, an Annex B H.264 byte stream
whose second IDR carries no_output_of_prior_pics_flag 1 (C.4.4).

The stream is 3 groups of 4 pictures at 64 by 64, High profile, with one B
picture before and one after each P picture, so the table reorders by one.
The decode order is IDR, P, B, B per group with composition offsets 0, 4, 2
and 6 within the group, so the presentation order is IDR, B, P, B. The
second group's IDR carries the flag 1, and the first and third carry 0.
h264_flag1.mp4 wraps the same pictures for the MP4 path, and
h264_flag1_inband.mp4 is its R19 form, an avc3 entry whose record carries
no arrays and whose parameter sets travel in the samples.
h264_flag1_norepeat.mp4 is the R20 form, whose parameter sets ride the
first IDR sample's own only, so the later start samples carry none in band
and the record carries none either. h264_sets_on_delta.mp4 is the S3 form,
whose first IDR sample carries the PPS 0 its own picture uses and whose
delta sample carries the distinct PPS 1 that the later IDR samples
reference, and h264_truncated_pps.mp4 is the S2 form, an avc1 record whose
picture parameter set is cut off after its length field.
Run from this directory, and the file lands beside this script:

    python3 craft_flag1.py

Every NAL unit is hand-written from Rec. ITU-T H.264 (08/2024) 7.3.2, 7.3.3
and 7.3.3.3.
"""

OUT = "h264_flag1.h264"
OUT_SIGNALLED = "h264_flag1_signal4.h264"
OUT_MP4 = "h264_flag1.mp4"
OUT_INBAND_MP4 = "h264_flag1_inband.mp4"
OUT_NOREPEAT_MP4 = "h264_flag1_norepeat.mp4"
OUT_DELTA_SETS_MP4 = "h264_sets_on_delta.mp4"
OUT_TRUNCATED_MP4 = "h264_truncated_pps.mp4"


def box(kind, payload):
    return (len(payload) + 8).to_bytes(4, "big") + kind + payload


def full_box(kind, payload):
    return box(kind, b"\x00\x00\x00\x00" + payload)


class Bits:
    """A big endian bit writer with the 7.2 exp-golomb forms and the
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


def sps(vui_reorder_bound=None):
    """7.3.2.1, High profile, 64 by 64, log2_max_pic_order_cnt_lsb 5. With a
    bound, the VUI's bitstream restriction signals max_num_reorder_frames
    and max_dec_frame_buffering at it, E.2.1."""
    w = Bits()
    w.u(8, 100)  # profile_idc, High
    w.u(8, 0)  # constraint flags
    w.u(8, 40)  # level_idc, level 4.0
    w.ue(0)  # seq_parameter_set_id
    w.ue(1)  # chroma_format_idc, 4:2:0
    w.ue(0)  # bit_depth_luma_minus8
    w.ue(0)  # bit_depth_chroma_minus8
    w.flag(0)  # qpprime_y_zero_transform_bypass_flag
    w.flag(0)  # seq_scaling_matrix_present_flag
    w.ue(0)  # log2_max_frame_num_minus4
    w.ue(0)  # pic_order_cnt_type
    w.ue(1)  # log2_max_pic_order_cnt_lsb_minus4
    w.ue(4)  # max_num_ref_frames
    w.flag(0)  # gaps_in_frame_num_value_allowed_flag
    w.ue(3)  # pic_width_in_mbs_minus1, 64 samples
    w.ue(3)  # pic_height_in_map_units_minus1
    w.flag(1)  # frame_mbs_only_flag
    w.flag(1)  # direct_8x8_inference_flag
    w.flag(0)  # frame_cropping_flag
    if vui_reorder_bound is None:
        w.flag(0)  # vui_parameters_present_flag
    else:
        w.flag(1)  # vui_parameters_present_flag
        w.flag(0)  # aspect_ratio_info_present_flag
        w.flag(0)  # overscan_info_present_flag
        w.flag(0)  # video_signal_type_present_flag
        w.flag(0)  # chroma_sample_loc_type_present_flag
        w.flag(0)  # timing_info_present_flag
        w.flag(0)  # nal_hrd_parameters_present_flag
        w.flag(0)  # vcl_hrd_parameters_present_flag
        w.flag(0)  # pic_struct_present_flag
        w.flag(1)  # bitstream_restriction_flag
        w.flag(0)  # motion_vectors_over_pic_boundaries_flag
        w.ue(0)  # max_bytes_per_pic_denom
        w.ue(0)  # max_bits_per_mb_denom
        w.ue(0)  # log2_max_mv_length_horizontal
        w.ue(0)  # log2_max_mv_length_vertical
        w.ue(vui_reorder_bound)  # max_num_reorder_frames
        w.ue(vui_reorder_bound)  # max_dec_frame_buffering
    return w.nal([0x67])


def pps(pps_id=0):
    """7.3.2.2, CAVLC, one slice group."""
    w = Bits()
    w.ue(pps_id)  # pic_parameter_set_id
    w.ue(0)  # seq_parameter_set_id
    w.flag(0)  # entropy_coding_mode_flag, CAVLC
    w.flag(0)  # bottom_field_pic_order_in_frame_present_flag
    w.ue(0)  # num_slice_groups_minus1
    w.ue(0)  # num_ref_idx_l0_default_active_minus1
    w.ue(0)  # num_ref_idx_l1_default_active_minus1
    w.flag(0)  # weighted_pred_flag
    w.u(2, 0)  # weighted_bipred_idc
    w.se(0)  # pic_init_qp_minus26
    w.se(0)  # pic_init_qs_minus26
    w.se(0)  # chroma_qp_index_offset
    w.flag(0)  # deblocking_filter_control_present_flag
    w.flag(0)  # constrained_intra_pred_flag
    w.flag(0)  # redundant_pic_cnt_present_flag
    return w.nal([0x68])


def idr(poc, no_output, pps_id=0):
    """7.3.3, an I slice of an IDR picture with the flag of C.4.4."""
    w = Bits()
    w.ue(0)  # first_mb_in_slice
    w.ue(7)  # slice_type I, all slices of the picture alike
    w.ue(pps_id)  # pic_parameter_set_id
    w.u(4, 0)  # frame_num
    w.ue(0)  # idr_pic_id
    w.u(5, poc)  # pic_order_cnt_lsb
    w.flag(1 if no_output else 0)  # no_output_of_prior_pics_flag
    w.flag(0)  # long_term_reference_flag
    w.se(0)  # slice_qp_delta
    w.u(8, 0x55)  # one byte of slice data
    return w.nal([0x65])  # nal_ref_idc 2, nal_unit_type 5


def p_slice(poc):
    """7.3.3, a reference P slice."""
    w = Bits()
    w.ue(0)  # first_mb_in_slice
    w.ue(5)  # slice_type P
    w.ue(0)  # pic_parameter_set_id
    w.u(4, 1)  # frame_num
    w.u(5, poc)  # pic_order_cnt_lsb
    w.flag(0)  # num_ref_idx_active_override_flag
    w.flag(0)  # ref_pic_list_modification_flag_l0
    w.flag(0)  # adaptive_ref_pic_marking_mode_flag
    w.se(0)  # slice_qp_delta
    w.u(8, 0x55)  # one byte of slice data
    return w.nal([0x41])  # nal_ref_idc 2, nal_unit_type 1


def b_slice(poc):
    """7.3.3, a non-reference B slice, which carries no marking."""
    w = Bits()
    w.ue(0)  # first_mb_in_slice
    w.ue(6)  # slice_type B
    w.ue(0)  # pic_parameter_set_id
    w.u(4, 1)  # frame_num
    w.u(5, poc)  # pic_order_cnt_lsb
    w.flag(1)  # direct_spatial_mv_pred_flag
    w.flag(0)  # num_ref_idx_active_override_flag
    w.flag(0)  # ref_pic_list_modification_flag_l0
    w.flag(0)  # ref_pic_list_modification_flag_l1
    w.se(0)  # slice_qp_delta
    w.u(8, 0x55)  # one byte of slice data
    return w.nal([0x01])  # nal_ref_idc 0, nal_unit_type 1


def build(path, bound=None):
    """Writes one stream: the parameter sets repeat before every IDR, as an
    encoder writing an Annex B stream does, so a decode may start at any
    group. With a bound, every SPS signals it in its bitstream
    restriction."""
    units = [sps(bound), pps()]
    for group in range(3):
        units.append(sps(bound))
        units.append(pps())
        base = group * 8
        units.append(idr(base, no_output=(group == 1)))
        units.append(p_slice(base + 4))
        units.append(b_slice(base + 2))
        units.append(b_slice(base + 6))
    with open(path, "wb") as out:
        out.write(b"".join(b"\x00\x00\x00\x01" + unit for unit in units))
    print(f"wrote {path}")


# The flag 1 fixture signals no reorder bound at all, so the bridge starts
# from this table's own measured depth of one, R11.
build(OUT)
# The signalled bound fixture measures the same reorder of one and signals
# four, so the bridge raises its starting depth to four, R11.
build(OUT_SIGNALLED, bound=4)


def avcc():
    """An AVCDecoderConfigurationRecord, ISO/IEC 14496-15 5.3.3.1, with the
    stream's SPS and PPS behind four byte lengths and the extension the
    clause requires after an AVCProfileIndication of 100: chroma format 1,
    the 4:2:0 of the SPS, 8 bit depths and no SPS extension."""
    sps_unit = sps()
    pps_unit = pps()
    body = bytes([1, 100, 0, 40, 0xFF, 0xE1])
    body += len(sps_unit).to_bytes(2, "big") + sps_unit
    body += bytes([1]) + len(pps_unit).to_bytes(2, "big") + pps_unit
    return body + bytes([0xFD, 0xF8, 0xF8, 0x00])


def avcc_inband():
    """The same record with no arrays at all, the avc3 entry's in band
    form, ISO/IEC 14496-15 5.3.3.1: the parameter sets travel in the
    samples, so the record names the length size and the profile, carries
    a zero count for its SPS array and its picture parameter sets, and
    ends with the extension the profile 100 record requires, chroma 4:2:0,
    8 bit depths and no SPS extension."""
    return bytes([1, 100, 0, 40, 0xFF, 0xE0, 0x00, 0xFD, 0xF8, 0xF8, 0x00])


def write_sample_table(path, entry, record, samples):
    """Writes one access unit per sample as an MP4 with the sample entry
    type `entry` carrying the decoder record `record`, no composition
    offsets, so the presentation order is the decode order."""
    lengths = [sum(4 + len(unit) for unit in sample) for sample in samples]
    count = len(samples)

    def length_prefixed(unit):
        return len(unit).to_bytes(4, "big") + unit

    mdat_payload = b"".join(b"".join(length_prefixed(u) for u in sample) for sample in samples)
    entry_body = bytes(78) + box(b"avcC", record)
    stsd = full_box(b"stsd", (1).to_bytes(4, "big") + box(entry, entry_body))
    stts = full_box(b"stts", (1).to_bytes(4, "big") + count.to_bytes(4, "big") + (512).to_bytes(4, "big"))
    stsz_body = (0).to_bytes(4, "big") + count.to_bytes(4, "big")
    stsz_body += b"".join(length.to_bytes(4, "big") for length in lengths)
    stsz = full_box(b"stsz", stsz_body)
    stsc = full_box(b"stsc", (1).to_bytes(4, "big") + (1).to_bytes(4, "big") + count.to_bytes(4, "big") + (1).to_bytes(4, "big"))

    def stco(offset):
        return full_box(b"stco", (1).to_bytes(4, "big") + offset.to_bytes(4, "big"))

    mdhd = full_box(b"mdhd", bytes(8) + (12800).to_bytes(4, "big") + (count * 512).to_bytes(4, "big") + bytes(4))
    hdlr = full_box(b"hdlr", bytes(4) + b"vide" + bytes(12))
    build_tree = lambda offset: box(b"moov", box(b"trak", box(b"mdia", mdhd + hdlr + box(b"minf", box(b"stbl", stsd + stts + stsz + stsc + stco(offset))))))
    mdat_at = len(build_tree(0)) + 8
    out = build_tree(mdat_at)
    out += (8 + len(mdat_payload)).to_bytes(4, "big") + b"mdat" + mdat_payload
    with open(path, "wb") as handle:
        handle.write(out)
    print(f"wrote {path}")


def flag1_mp4_samples():
    """The flag 1 pictures, one access unit per sample, with the parameter
    sets before each IDR sample's own."""
    samples = []
    for group in range(3):
        base = group * 8
        samples.append([sps(), pps(), idr(base, no_output=(group == 1))])
        samples.append([p_slice(base + 4)])
        samples.append([b_slice(base + 2)])
        samples.append([b_slice(base + 6)])
    return samples


def build_mp4(path=OUT_MP4, entry=b"avc1", record=None, sets_in=(0, 1, 2)):
    """Writes the same pictures as an MP4, one access unit per sample with
    the parameter sets before each IDR sample's own unless its group is
    outside `sets_in`, so the demuxer's avcC scan reads each IDR's flag
    from its slice header. An avc1 entry carries them in the record's
    arrays, the out of band form, and an avc3 one with an empty record
    leaves them in the samples, the in band form, R19."""
    if record is None:
        record = avcc()
    samples = []
    for group in range(3):
        base = group * 8
        # One access unit per sample: the parameter sets ride the IDR
        # sample's own, and the P and the two B pictures follow.
        idr_sample = [idr(base, no_output=(group == 1))]
        if group in sets_in:
            idr_sample = [sps(), pps()] + idr_sample
        samples.append(idr_sample)
        samples.append([p_slice(base + 4)])
        samples.append([b_slice(base + 2)])
        samples.append([b_slice(base + 6)])
    write_sample_table(path, entry, record, samples)


def build_sets_on_delta_mp4():
    """S3, the pass 9 S1 form: the delta sample after the first IDR carries
    the distinct PPS 1, which the second and third groups' IDR samples
    reference, so a set no start sample carried is still all a later IDR
    has. The avc3 record carries no arrays, the first sample carries the
    SPS and the PPS 0 its own picture uses, and the delta sample's PPS 1
    is what the later IDRs need, so every referenced parameter set is
    available before first use and a walk reading sets only at random
    access starts still misses it."""
    samples = [
        [sps(), pps(0), idr(0, no_output=False)],
        [pps(1), p_slice(4)],
        [b_slice(2)],
        [b_slice(6)],
        [idr(8, no_output=True, pps_id=1)],
        [p_slice(12)],
        [b_slice(10)],
        [b_slice(14)],
        [idr(16, no_output=False, pps_id=1)],
        [p_slice(20)],
        [b_slice(18)],
        [b_slice(22)],
    ]
    write_sample_table(OUT_DELTA_SETS_MP4, b"avc3", avcc_inband(), samples)


def build_truncated_pps_mp4():
    """S2: an avc1 record whose SPS parses and whose picture parameter set
    is cut off after its length field, so the discard scan's seeding fails
    and the walk carries on into the samples' own sets. The marks are the
    record form's own."""
    sps_unit = sps()
    pps_unit = pps()
    record = bytes([1, 100, 0, 40, 0xFF, 0xE1])
    record += len(sps_unit).to_bytes(2, "big") + sps_unit
    record += bytes([1]) + len(pps_unit).to_bytes(2, "big")
    write_sample_table(OUT_TRUNCATED_MP4, b"avc1", record, flag1_mp4_samples())


build_mp4()
build_mp4(path=OUT_INBAND_MP4, entry=b"avc3", record=avcc_inband())
# R20: the later IDR samples carry no parameter sets, so a seek to their
# groups has none in band and the record carries none either.
build_mp4(path=OUT_NOREPEAT_MP4, entry=b"avc3", record=avcc_inband(), sets_in=(0,))
build_sets_on_delta_mp4()
build_truncated_pps_mp4()
