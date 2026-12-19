/* H.264 parser and VA-API VLD descriptor builder for the Linux native video
 * backend.
 * Syntax references: ITU-T Rec. H.264 (08/2021), clauses 7.3 and 8.2.
 */
#include "h264.h"
#include "bitreader.h"

#include <limits.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

static int profile_is_high(int profile_idc)
{
    switch (profile_idc) {
    case 100: case 110: case 122: case 244: case 44:
    case 83: case 86: case 118: case 128: case 138:
    case 139: case 134: case 135:
        return 1;
    default:
        return 0;
    }
}

static int nal_header(const uint8_t *nal, size_t length, int *nal_ref_idc, int *nal_unit_type)
{
    if (length < 1 || (nal[0] & 0x80u) != 0)
        return H264_ERR_DATA;
    *nal_ref_idc = (nal[0] >> 5) & 0x03;
    *nal_unit_type = nal[0] & 0x1f;
    return H264_OK;
}

/* Parse a scaling list only to skip it. This qualification build refuses
 * streams that carry custom matrices rather than approximating them. */
static int skip_scaling_list(BitReader *br, int size)
{
    int last_scale = 8;
    int next_scale = 8;
    for (int j = 0; j < size; ++j) {
        if (next_scale != 0) {
            const int delta = br_se(br);
            next_scale = (last_scale + delta + 256) % 256;
            if (!br_ok(br))
                return H264_ERR_DATA;
        }
        last_scale = next_scale == 0 ? last_scale : next_scale;
    }
    return H264_OK;
}

static int skip_scaling_matrix(BitReader *br, int count, int size)
{
    for (int i = 0; i < count; ++i) {
        const int present = (int)br_u(br, 1);
        if (!br_ok(br))
            return H264_ERR_DATA;
        if (present) {
            const int result = skip_scaling_list(br, size);
            if (result != H264_OK)
                return result;
        }
    }
    return H264_OK;
}

H264Dec *h264_new(void)
{
    H264Dec *dec = calloc(1, sizeof(*dec));
    if (dec)
        dec->max_long_term_frame_idx = -1;
    return dec;
}

void h264_free(H264Dec *dec)
{
    free(dec);
}

static int parse_sps(H264Dec *dec, BitReader *br)
{
    H264Sps sps;
    memset(&sps, 0, sizeof(sps));

    sps.profile_idc = (int)br_u(br, 8);
    (void)br_u(br, 8); /* constraint_set flags and reserved bits */
    sps.level_idc = (int)br_u(br, 8);
    const int sps_id = (int)br_ue(br);
    if (!br_ok(br) || sps_id < 0 || sps_id >= H264_MAX_SPS)
        return H264_ERR_DATA;

    sps.chroma_format_idc = 1;
    if (profile_is_high(sps.profile_idc)) {
        sps.chroma_format_idc = (int)br_ue(br);
        if (!br_ok(br))
            return H264_ERR_DATA;
        if (sps.chroma_format_idc == 3) {
            sps.separate_colour_plane_flag = (int)br_u(br, 1);
            if (sps.separate_colour_plane_flag)
                return H264_ERR_UNSUPPORTED;
        }
        sps.bit_depth_luma_minus8 = (int)br_ue(br);
        sps.bit_depth_chroma_minus8 = (int)br_ue(br);
        (void)br_u(br, 1); /* qpprime_y_zero_transform_bypass_flag */
        const int scaling_present = (int)br_u(br, 1);
        if (!br_ok(br))
            return H264_ERR_DATA;
        if (scaling_present) {
            /* Custom matrices are not supported in this qualification build. */
            const int result = skip_scaling_matrix(br,
                sps.chroma_format_idc == 3 ? 12 : 8, 16);
            if (result != H264_OK)
                return result;
            return H264_ERR_UNSUPPORTED;
        }
    }
    if (sps.chroma_format_idc != 1)
        return H264_ERR_UNSUPPORTED;
    if (sps.bit_depth_luma_minus8 != 0 || sps.bit_depth_chroma_minus8 != 0)
        return H264_ERR_UNSUPPORTED;

    const int log2_max_frame_num_minus4 = (int)br_ue(br);
    if (!br_ok(br) || log2_max_frame_num_minus4 < 0
        || log2_max_frame_num_minus4 > 12)
        return H264_ERR_DATA;
    sps.log2_max_frame_num = log2_max_frame_num_minus4 + 4;
    sps.pic_order_cnt_type = (int)br_ue(br);
    if (!br_ok(br) || sps.pic_order_cnt_type < 0
        || sps.pic_order_cnt_type > 2)
        return H264_ERR_DATA;
    if (sps.pic_order_cnt_type == 0) {
        const int log2_max_poc_lsb_minus4 = (int)br_ue(br);
        if (!br_ok(br) || log2_max_poc_lsb_minus4 < 0
            || log2_max_poc_lsb_minus4 > 12)
            return H264_ERR_DATA;
        sps.log2_max_pic_order_cnt_lsb = log2_max_poc_lsb_minus4 + 4;
    } else if (sps.pic_order_cnt_type == 1) {
        sps.delta_pic_order_always_zero_flag = (int)br_u(br, 1);
        sps.offset_for_non_ref_pic = br_se(br);
        sps.offset_for_top_to_bottom_field = br_se(br);
        sps.num_ref_frames_in_pic_order_cnt_cycle = (int)br_ue(br);
        if (!br_ok(br) || sps.num_ref_frames_in_pic_order_cnt_cycle < 0
            || sps.num_ref_frames_in_pic_order_cnt_cycle > 255)
            return H264_ERR_UNSUPPORTED;
        if (sps.offset_for_non_ref_pic < -(1 << 20)
            || sps.offset_for_non_ref_pic > (1 << 20)
            || sps.offset_for_top_to_bottom_field < -(1 << 20)
            || sps.offset_for_top_to_bottom_field > (1 << 20))
            return H264_ERR_DATA;
        for (int i = 0; i < sps.num_ref_frames_in_pic_order_cnt_cycle; ++i) {
            const int offset = br_se(br);
            if (offset < -(1 << 20) || offset > (1 << 20))
                return H264_ERR_DATA;
            sps.offset_for_ref_frame[i] = offset;
        }
    }
    if (!br_ok(br))
        return H264_ERR_DATA;

    sps.max_num_ref_frames = (int)br_ue(br);
    sps.gaps_in_frame_num_value_allowed_flag = (int)br_u(br, 1);
    sps.pic_width_in_mbs_minus1 = (int)br_ue(br);
    sps.pic_height_in_map_units_minus1 = (int)br_ue(br);
    sps.frame_mbs_only_flag = (int)br_u(br, 1);
    if (!sps.frame_mbs_only_flag) {
        sps.mb_adaptive_frame_field_flag = (int)br_u(br, 1);
        return H264_ERR_UNSUPPORTED;
    }
    sps.direct_8x8_inference_flag = (int)br_u(br, 1);
    const int frame_cropping_flag = (int)br_u(br, 1);
    if (frame_cropping_flag) {
        sps.frame_crop_left = (int)br_ue(br);
        sps.frame_crop_right = (int)br_ue(br);
        sps.frame_crop_top = (int)br_ue(br);
        sps.frame_crop_bottom = (int)br_ue(br);
    }
    const int vui_present = (int)br_u(br, 1);
    (void)vui_present;
    if (!br_ok(br))
        return H264_ERR_DATA;
    if (sps.max_num_ref_frames < 0 || sps.max_num_ref_frames > 16
        || sps.pic_width_in_mbs_minus1 < 0
        || sps.pic_width_in_mbs_minus1 > 4095
        || sps.pic_height_in_map_units_minus1 < 0
        || sps.pic_height_in_map_units_minus1 > 4095
        || sps.frame_crop_left < 0 || sps.frame_crop_right < 0
        || sps.frame_crop_top < 0 || sps.frame_crop_bottom < 0)
        return H264_ERR_UNSUPPORTED;

    sps.coded_width = (sps.pic_width_in_mbs_minus1 + 1) * 16;
    sps.coded_height = (sps.pic_height_in_map_units_minus1 + 1) * 16;
    const int crop_unit_x = sps.chroma_format_idc == 1 ? 2 : 1;
    const int crop_unit_y = sps.chroma_format_idc == 1 ? 2 : 1;
    const int64_t crop_x = ((int64_t)sps.frame_crop_left
                            + sps.frame_crop_right) * crop_unit_x;
    const int64_t crop_y = ((int64_t)sps.frame_crop_top
                            + sps.frame_crop_bottom) * crop_unit_y;
    const int64_t width = (int64_t)sps.coded_width - crop_x;
    const int64_t height = (int64_t)sps.coded_height - crop_y;
    if (width <= 0 || height <= 0 || width > INT_MAX || height > INT_MAX
        || width > sps.coded_width || height > sps.coded_height)
        return H264_ERR_DATA;
    sps.width = (int)width;
    sps.height = (int)height;
    sps.valid = 1;
    dec->sps[sps_id] = sps;
    return H264_OK;
}

static int parse_pps(H264Dec *dec, BitReader *br)
{
    H264Pps pps;
    memset(&pps, 0, sizeof(pps));
    pps.pps_id = (int)br_ue(br);
    pps.sps_id = (int)br_ue(br);
    if (!br_ok(br) || pps.pps_id < 0 || pps.pps_id >= H264_MAX_PPS
        || pps.sps_id < 0 || pps.sps_id >= H264_MAX_SPS)
        return H264_ERR_DATA;
    pps.entropy_coding_mode_flag = (int)br_u(br, 1);
    pps.bottom_field_pic_order_in_frame_present_flag = (int)br_u(br, 1);
    pps.num_slice_groups_minus1 = (int)br_ue(br);
    if (!br_ok(br))
        return H264_ERR_DATA;
    if (pps.num_slice_groups_minus1 != 0)
        return H264_ERR_UNSUPPORTED;
    pps.num_ref_idx_l0_default_active_minus1 = (int)br_ue(br);
    pps.num_ref_idx_l1_default_active_minus1 = (int)br_ue(br);
    pps.weighted_pred_flag = (int)br_u(br, 1);
    pps.weighted_bipred_idc = (int)br_u(br, 2);
    pps.pic_init_qp_minus26 = br_se(br);
    pps.pic_init_qs_minus26 = br_se(br);
    pps.chroma_qp_index_offset = br_se(br);
    pps.deblocking_filter_control_present_flag = (int)br_u(br, 1);
    pps.constrained_intra_pred_flag = (int)br_u(br, 1);
    pps.redundant_pic_cnt_present_flag = (int)br_u(br, 1);
    if (!br_ok(br))
        return H264_ERR_DATA;
    pps.transform_8x8_mode_flag = 0;
    pps.second_chroma_qp_index_offset = pps.chroma_qp_index_offset;
    if (br_more_rbsp_data(br)) {
        pps.transform_8x8_mode_flag = (int)br_u(br, 1);
        const int scaling_present = (int)br_u(br, 1);
        if (!br_ok(br))
            return H264_ERR_DATA;
        if (scaling_present) {
            const int result = skip_scaling_matrix(br, 8, 16);
            if (result != H264_OK)
                return result;
            return H264_ERR_UNSUPPORTED;
        }
        pps.second_chroma_qp_index_offset = br_se(br);
        if (!br_ok(br))
            return H264_ERR_DATA;
    }
    if (pps.num_ref_idx_l0_default_active_minus1 < 0
        || pps.num_ref_idx_l0_default_active_minus1 > 31
        || pps.num_ref_idx_l1_default_active_minus1 < 0
        || pps.num_ref_idx_l1_default_active_minus1 > 31)
        return H264_ERR_UNSUPPORTED;
    if (pps.weighted_bipred_idc > 2
        || pps.pic_init_qp_minus26 < -26 || pps.pic_init_qp_minus26 > 25
        || pps.pic_init_qs_minus26 < -26 || pps.pic_init_qs_minus26 > 25
        || pps.chroma_qp_index_offset < -12
        || pps.chroma_qp_index_offset > 12
        || pps.second_chroma_qp_index_offset < -12
        || pps.second_chroma_qp_index_offset > 12)
        return H264_ERR_DATA;
    if (!dec->sps[pps.sps_id].valid)
        return H264_ERR_MISSING;
    pps.valid = 1;
    dec->pps[pps.pps_id] = pps;
    return H264_OK;
}

int h264_parse_sps(H264Dec *dec, const uint8_t *nal, size_t length)
{
    int nal_ref_idc, nal_unit_type;
    if (nal_header(nal, length, &nal_ref_idc, &nal_unit_type) != H264_OK)
        return H264_ERR_DATA;
    (void)nal_ref_idc;
    if (nal_unit_type != 7)
        return H264_ERR_DATA;
    uint8_t *rbsp = malloc(length);
    if (!rbsp)
        return H264_ERR_MEMORY;
    const size_t rbsp_len = rbsp_filter(nal + 1, length - 1, rbsp, length);
    if (rbsp_len == 0) {
        free(rbsp);
        return H264_ERR_DATA;
    }
    BitReader br;
    br_init(&br, rbsp, rbsp_len);
    const int result = parse_sps(dec, &br);
    free(rbsp);
    return result;
}

int h264_parse_pps(H264Dec *dec, const uint8_t *nal, size_t length)
{
    int nal_ref_idc, nal_unit_type;
    if (nal_header(nal, length, &nal_ref_idc, &nal_unit_type) != H264_OK)
        return H264_ERR_DATA;
    (void)nal_ref_idc;
    if (nal_unit_type != 8)
        return H264_ERR_DATA;
    uint8_t *rbsp = malloc(length);
    if (!rbsp)
        return H264_ERR_MEMORY;
    const size_t rbsp_len = rbsp_filter(nal + 1, length - 1, rbsp, length);
    if (rbsp_len == 0) {
        free(rbsp);
        return H264_ERR_DATA;
    }
    BitReader br;
    br_init(&br, rbsp, rbsp_len);
    const int result = parse_pps(dec, &br);
    free(rbsp);
    return result;
}

static int parse_ref_mods(BitReader *br, H264RefMod *mods, int *count)
{
    for (;;) {
        if (*count >= H264_MAX_MODS)
            return H264_ERR_UNSUPPORTED;
        const int idc = (int)br_ue(br);
        if (!br_ok(br))
            return H264_ERR_DATA;
        if (idc == 3)
            return H264_OK;
        H264RefMod *mod = &mods[(*count)++];
        mod->idc = idc;
        if (idc == 0 || idc == 1) {
            mod->abs_diff_pic_num_minus1 = (int)br_ue(br);
            if (mod->abs_diff_pic_num_minus1 < 0
                || mod->abs_diff_pic_num_minus1 > 65535)
                return H264_ERR_DATA;
        } else if (idc == 2) {
            mod->long_term_pic_num = (int)br_ue(br);
            if (mod->long_term_pic_num < 0 || mod->long_term_pic_num > 65535)
                return H264_ERR_DATA;
        } else {
            return H264_ERR_DATA;
        }
        if (!br_ok(br))
            return H264_ERR_DATA;
    }
}

static int parse_pred_weight_table_br(BitReader *br, H264Slice *slice,
                                      const H264Sps *sps, int slice_type_nos)
{
    slice->luma_log2_weight_denom = (int)br_ue(br);
    if (!br_ok(br) || slice->luma_log2_weight_denom > 7)
        return H264_ERR_DATA;
    if (sps->chroma_format_idc != 0) {
        slice->chroma_log2_weight_denom = (int)br_ue(br);
        if (!br_ok(br) || slice->chroma_log2_weight_denom > 7)
            return H264_ERR_DATA;
    }
    const int l0 = slice->num_ref_idx_l0_active_minus1;
    for (int i = 0; i <= l0; ++i) {
        slice->luma_weight_l0_flag[i] = (int)br_u(br, 1);
        if (slice->luma_weight_l0_flag[i]) {
            slice->luma_weight_l0[i] = br_se(br);
            slice->luma_offset_l0[i] = br_se(br);
            if (slice->luma_weight_l0[i] < -128
                || slice->luma_weight_l0[i] > 127
                || slice->luma_offset_l0[i] < -128
                || slice->luma_offset_l0[i] > 127)
                return H264_ERR_DATA;
        }
        if (sps->chroma_format_idc != 0) {
            slice->chroma_weight_l0_flag[i] = (int)br_u(br, 1);
            if (slice->chroma_weight_l0_flag[i]) {
                for (int j = 0; j < 2; ++j) {
                    slice->chroma_weight_l0[i][j] = br_se(br);
                    slice->chroma_offset_l0[i][j] = br_se(br);
                    if (slice->chroma_weight_l0[i][j] < -128
                        || slice->chroma_weight_l0[i][j] > 127
                        || slice->chroma_offset_l0[i][j] < -128
                        || slice->chroma_offset_l0[i][j] > 127)
                        return H264_ERR_DATA;
                }
            }
        }
        if (!br_ok(br))
            return H264_ERR_DATA;
    }
    if (slice_type_nos == 1 /* B */) {
        const int l1 = slice->num_ref_idx_l1_active_minus1;
        for (int i = 0; i <= l1; ++i) {
            slice->luma_weight_l1_flag[i] = (int)br_u(br, 1);
            if (slice->luma_weight_l1_flag[i]) {
                slice->luma_weight_l1[i] = br_se(br);
                slice->luma_offset_l1[i] = br_se(br);
                if (slice->luma_weight_l1[i] < -128
                    || slice->luma_weight_l1[i] > 127
                    || slice->luma_offset_l1[i] < -128
                    || slice->luma_offset_l1[i] > 127)
                    return H264_ERR_DATA;
            }
            if (sps->chroma_format_idc != 0) {
                slice->chroma_weight_l1_flag[i] = (int)br_u(br, 1);
                if (slice->chroma_weight_l1_flag[i]) {
                    for (int j = 0; j < 2; ++j) {
                        slice->chroma_weight_l1[i][j] = br_se(br);
                        slice->chroma_offset_l1[i][j] = br_se(br);
                        if (slice->chroma_weight_l1[i][j] < -128
                            || slice->chroma_weight_l1[i][j] > 127
                            || slice->chroma_offset_l1[i][j] < -128
                            || slice->chroma_offset_l1[i][j] > 127)
                            return H264_ERR_DATA;
                    }
                }
            }
            if (!br_ok(br))
                return H264_ERR_DATA;
        }
    }
    return H264_OK;
}

static int parse_dec_ref_pic_marking(BitReader *br, H264Slice *slice)
{
    if (slice->nal_unit_type == 5) {
        slice->no_output_of_prior_pics_flag = (int)br_u(br, 1);
        slice->long_term_reference_flag = (int)br_u(br, 1);
        return br_ok(br) ? H264_OK : H264_ERR_DATA;
    }
    slice->adaptive_ref_pic_marking_mode_flag = (int)br_u(br, 1);
    if (!slice->adaptive_ref_pic_marking_mode_flag)
        return br_ok(br) ? H264_OK : H264_ERR_DATA;
    for (;;) {
        if (slice->num_mmco >= H264_MAX_MMCO)
            return H264_ERR_UNSUPPORTED;
        const int op = (int)br_ue(br);
        if (!br_ok(br))
            return H264_ERR_DATA;
        if (op == 0)
            return H264_OK;
        H264Mmco *mmco = &slice->mmco[slice->num_mmco++];
        mmco->op = op;
        if (op == 1) {
            mmco->difference_of_pic_nums_minus1 = (int)br_ue(br);
            if (mmco->difference_of_pic_nums_minus1 < 0
                || mmco->difference_of_pic_nums_minus1 > 65535)
                return H264_ERR_DATA;
        } else if (op == 2) {
            mmco->long_term_pic_num = (int)br_ue(br);
            if (mmco->long_term_pic_num < 0 || mmco->long_term_pic_num > 65535)
                return H264_ERR_DATA;
        } else if (op == 3) {
            mmco->difference_of_pic_nums_minus1 = (int)br_ue(br);
            mmco->long_term_frame_idx = (int)br_ue(br);
            if (mmco->difference_of_pic_nums_minus1 < 0
                || mmco->difference_of_pic_nums_minus1 > 65535
                || mmco->long_term_frame_idx < 0
                || mmco->long_term_frame_idx > 15)
                return H264_ERR_DATA;
        } else if (op == 4) {
            mmco->max_long_term_frame_idx_plus1 = (int)br_ue(br);
            if (mmco->max_long_term_frame_idx_plus1 < 0
                || mmco->max_long_term_frame_idx_plus1 > 16)
                return H264_ERR_DATA;
        } else if (op == 5) {
            /* no operands */
        } else if (op == 6) {
            mmco->long_term_frame_idx = (int)br_ue(br);
            if (mmco->long_term_frame_idx < 0
                || mmco->long_term_frame_idx > 15)
                return H264_ERR_DATA;
        } else {
            return H264_ERR_DATA;
        }
        if (!br_ok(br))
            return H264_ERR_DATA;
    }
}

int h264_parse_slice(H264Dec *dec, const uint8_t *nal, size_t length, H264Slice *slice)
{
    int nal_ref_idc, nal_unit_type;
    if (nal_header(nal, length, &nal_ref_idc, &nal_unit_type) != H264_OK)
        return H264_ERR_DATA;
    if (nal_unit_type != 1 && nal_unit_type != 5)
        return H264_ERR_DATA;
    uint8_t *rbsp = malloc(length);
    if (!rbsp)
        return H264_ERR_MEMORY;
    const size_t rbsp_len = rbsp_filter(nal + 1, length - 1, rbsp, length);
    if (rbsp_len == 0) {
        free(rbsp);
        return H264_ERR_DATA;
    }
    BitReader br;
    br_init(&br, rbsp, rbsp_len);
    memset(slice, 0, sizeof(*slice));
    slice->nal_ref_idc = nal_ref_idc;
    slice->nal_unit_type = nal_unit_type;
    slice->nal_size = (int)length;
    slice->nal_ptr = nal;

    slice->first_mb_in_slice = (int)br_ue(&br);
    slice->slice_type = (int)br_ue(&br);
    slice->pps_id = (int)br_ue(&br);
    if (!br_ok(&br) || slice->slice_type > 9 || slice->pps_id < 0
        || slice->pps_id >= H264_MAX_PPS || slice->first_mb_in_slice < 0
        || slice->first_mb_in_slice > 65535)
        goto bad;
    const H264Pps *pps = &dec->pps[slice->pps_id];
    if (!pps->valid)
        goto missing;
    const H264Sps *sps = &dec->sps[pps->sps_id];
    if (!sps->valid)
        goto missing;
    const int slice_type_nos = slice->slice_type % 5;

    slice->frame_num = (int)br_u(&br, (unsigned)sps->log2_max_frame_num);
    if (!br_ok(&br))
        goto bad;
    if (nal_unit_type == 5) {
        slice->idr_pic_id = (int)br_ue(&br);
        if (slice->idr_pic_id < 0 || slice->idr_pic_id > 65535)
            goto bad;
    }
    if (sps->pic_order_cnt_type == 0) {
        slice->pic_order_cnt_lsb = (int)br_u(&br, (unsigned)sps->log2_max_pic_order_cnt_lsb);
        if (pps->bottom_field_pic_order_in_frame_present_flag) {
            slice->delta_pic_order_cnt_bottom = br_se(&br);
            if (slice->delta_pic_order_cnt_bottom < -(1 << 20)
                || slice->delta_pic_order_cnt_bottom > (1 << 20))
                goto bad;
        }
    } else if (sps->pic_order_cnt_type == 1) {
        if (!sps->delta_pic_order_always_zero_flag) {
            slice->delta_pic_order_cnt[0] = br_se(&br);
            if (slice->delta_pic_order_cnt[0] < -(1 << 20)
                || slice->delta_pic_order_cnt[0] > (1 << 20))
                goto bad;
        }
        if (pps->bottom_field_pic_order_in_frame_present_flag) {
            slice->delta_pic_order_cnt[1] = br_se(&br);
            if (slice->delta_pic_order_cnt[1] < -(1 << 20)
                || slice->delta_pic_order_cnt[1] > (1 << 20))
                goto bad;
        }
    }
    if (pps->redundant_pic_cnt_present_flag) {
        slice->redundant_pic_cnt = (int)br_ue(&br);
        if (slice->redundant_pic_cnt < 0 || slice->redundant_pic_cnt > 127)
            goto bad;
    }
    if (slice_type_nos == 1) /* B */
        slice->direct_spatial_mv_pred_flag = (int)br_u(&br, 1);
    if (slice_type_nos == 0 || slice_type_nos == 1 || slice_type_nos == 3) {
        slice->num_ref_idx_active_override_flag = (int)br_u(&br, 1);
        if (slice->num_ref_idx_active_override_flag) {
            slice->num_ref_idx_l0_active_minus1 = (int)br_ue(&br);
            if (slice_type_nos == 1)
                slice->num_ref_idx_l1_active_minus1 = (int)br_ue(&br);
        } else {
            slice->num_ref_idx_l0_active_minus1 = pps->num_ref_idx_l0_default_active_minus1;
            slice->num_ref_idx_l1_active_minus1 = pps->num_ref_idx_l1_default_active_minus1;
        }
    }
    if (slice->num_ref_idx_l0_active_minus1 < 0
        || slice->num_ref_idx_l0_active_minus1 > 31
        || slice->num_ref_idx_l1_active_minus1 < 0
        || slice->num_ref_idx_l1_active_minus1 > 31)
        goto unsupported;
    if (slice_type_nos != 2 && slice_type_nos != 4) {
        slice->ref_pic_list_modification_flag_l0 = (int)br_u(&br, 1);
        if (slice->ref_pic_list_modification_flag_l0) {
            const int result = parse_ref_mods(&br, slice->mods_l0, &slice->num_mods_l0);
            if (result != H264_OK) {
                free(rbsp);
                return result;
            }
        }
        if (slice_type_nos == 1) {
            slice->ref_pic_list_modification_flag_l1 = (int)br_u(&br, 1);
            if (slice->ref_pic_list_modification_flag_l1) {
                const int result = parse_ref_mods(&br, slice->mods_l1, &slice->num_mods_l1);
                if (result != H264_OK) {
                    free(rbsp);
                    return result;
                }
            }
        }
    }
    if ((pps->weighted_pred_flag && (slice_type_nos == 0 || slice_type_nos == 3))
        || (pps->weighted_bipred_idc == 1 && slice_type_nos == 1)) {
        const int result = parse_pred_weight_table_br(&br, slice, sps, slice_type_nos);
        if (result != H264_OK) {
            free(rbsp);
            return result;
        }
    }
    if (slice->nal_ref_idc != 0) {
        const int result = parse_dec_ref_pic_marking(&br, slice);
        if (result != H264_OK) {
            free(rbsp);
            return result;
        }
    }
    if (pps->entropy_coding_mode_flag && slice_type_nos != 2 && slice_type_nos != 4) {
        slice->cabac_init_idc = (int)br_ue(&br);
        if (slice->cabac_init_idc < 0 || slice->cabac_init_idc > 2)
            goto bad;
    }
    slice->slice_qp_delta = br_se(&br);
    {
        const int qp = 26 + pps->pic_init_qp_minus26 + slice->slice_qp_delta;
        if (qp < 0 || qp > 51)
            goto bad;
    }
    if (slice_type_nos == 3 || slice_type_nos == 4) {
        if (slice_type_nos == 3)
            (void)br_u(&br, 1); /* sp_for_switch_flag */
        (void)br_se(&br);       /* slice_qs_delta */
    }
    if (pps->deblocking_filter_control_present_flag) {
        slice->disable_deblocking_filter_idc = (int)br_ue(&br);
        if (slice->disable_deblocking_filter_idc < 0
            || slice->disable_deblocking_filter_idc > 2)
            goto bad;
        if (slice->disable_deblocking_filter_idc != 1) {
            slice->slice_alpha_c0_offset_div2 = br_se(&br);
            slice->slice_beta_offset_div2 = br_se(&br);
            if (slice->slice_alpha_c0_offset_div2 < -6
                || slice->slice_alpha_c0_offset_div2 > 6
                || slice->slice_beta_offset_div2 < -6
                || slice->slice_beta_offset_div2 > 6)
                goto bad;
        }
    }
    if (!br_ok(&br))
        goto bad;
    slice->slice_data_bit_offset = (int)(8u + br_bits_read(&br));
    free(rbsp);
    return H264_OK;

missing:
    free(rbsp);
    return H264_ERR_MISSING;
unsupported:
    free(rbsp);
    return H264_ERR_UNSUPPORTED;
bad:
    free(rbsp);
    return H264_ERR_DATA;
}

static void fill_va_pic(VAPictureH264 *pic, VASurfaceID surface, int frame_idx,
                        int flags, int top, int bottom)
{
    memset(pic, 0, sizeof(*pic));
    pic->picture_id = surface;
    pic->frame_idx = (uint32_t)frame_idx;
    pic->flags = (uint32_t)flags;
    pic->TopFieldOrderCnt = top;
    pic->BottomFieldOrderCnt = bottom;
}

static void fill_invalid_va_pic(VAPictureH264 *pic)
{
    fill_va_pic(pic, VA_INVALID_SURFACE, 0, VA_PICTURE_H264_INVALID, 0, 0);
}

static void fill_ref_va_pic(VAPictureH264 *pic, const H264Ref *ref)
{
    if (ref->long_term) {
        fill_va_pic(pic, ref->surface, ref->long_term_frame_idx,
                    VA_PICTURE_H264_LONG_TERM_REFERENCE, ref->poc, ref->poc);
    } else {
        fill_va_pic(pic, ref->surface, ref->frame_num,
                    VA_PICTURE_H264_SHORT_TERM_REFERENCE, ref->poc, ref->poc);
    }
}

static int find_short_term(const H264Dec *dec, int pic_num)
{
    for (int i = 0; i < dec->num_refs; ++i) {
        if (!dec->refs[i].long_term && dec->refs[i].pic_num == pic_num)
            return i;
    }
    return -1;
}

static int find_long_term(const H264Dec *dec, int long_term_pic_num)
{
    for (int i = 0; i < dec->num_refs; ++i) {
        if (dec->refs[i].long_term
            && dec->refs[i].long_term_pic_num == long_term_pic_num)
            return i;
    }
    return -1;
}

static void remove_ref(H264Dec *dec, int index)
{
    if (index < 0 || index >= dec->num_refs)
        return;
    for (int i = index; i + 1 < dec->num_refs; ++i)
        dec->refs[i] = dec->refs[i + 1];
    --dec->num_refs;
}

static void clear_refs(H264Dec *dec)
{
    dec->num_refs = 0;
}

static int add_ref(H264Dec *dec, VASurfaceID surface, int frame_num, int poc,
                   int long_term, int long_term_frame_idx)
{
    if (dec->num_refs >= H264_MAX_REFS)
        return H264_ERR_OVERFLOW;
    H264Ref *ref = &dec->refs[dec->num_refs++];
    memset(ref, 0, sizeof(*ref));
    ref->surface = surface;
    ref->frame_num = frame_num;
    ref->poc = poc;
    ref->long_term = long_term;
    ref->long_term_frame_idx = long_term_frame_idx;
    ref->long_term_pic_num = long_term_frame_idx;
    ref->pic_num = frame_num;
    ref->frame_num_wrap = frame_num;
    return H264_OK;
}

/* Mark a DPB entry long-term. The entry is located again because removing a
 * conflicting long-term index can shift the array. */
static int mark_long_term(H264Dec *dec, int index, int long_term_frame_idx)
{
    if (index < 0 || index >= dec->num_refs)
        return H264_ERR_DATA;
    const VASurfaceID surface = dec->refs[index].surface;
    for (int i = 0; i < dec->num_refs; ++i) {
        if (dec->refs[i].surface != surface && dec->refs[i].long_term
            && dec->refs[i].long_term_frame_idx == long_term_frame_idx) {
            remove_ref(dec, i);
            break;
        }
    }
    for (int i = 0; i < dec->num_refs; ++i) {
        if (dec->refs[i].surface == surface) {
            dec->refs[i].long_term = 1;
            dec->refs[i].long_term_frame_idx = long_term_frame_idx;
            dec->refs[i].long_term_pic_num = long_term_frame_idx;
            return H264_OK;
        }
    }
    return H264_ERR_DATA;
}

int h264_begin_picture(H264Dec *dec, H264Slice *slice)
{
    const H264Pps *pps = &dec->pps[slice->pps_id];
    const H264Sps *sps = &dec->sps[pps->sps_id];
    if (!pps->valid || !sps->valid)
        return H264_ERR_MISSING;
    dec->max_frame_num = 1 << sps->log2_max_frame_num;

    if (slice->nal_unit_type == 5) {
        clear_refs(dec);
        dec->max_long_term_frame_idx = -1;
        dec->prev_poc_msb = 0;
        dec->prev_poc_lsb = 0;
        dec->prev_frame_num = 0;
        dec->prev_frame_num_offset = 0;
        slice->poc = 0;
        slice->poc_msb = 0;
        slice->poc_lsb = 0;
        slice->top_field_order_cnt = 0;
        slice->bottom_field_order_cnt = 0;
    } else if (sps->pic_order_cnt_type == 0) {
        const int max_poc_lsb = 1 << sps->log2_max_pic_order_cnt_lsb;
        const int prev_msb = dec->prev_poc_msb;
        const int prev_lsb = dec->prev_poc_lsb;
        const int lsb = slice->pic_order_cnt_lsb;
        int64_t msb64;
        if (lsb < prev_lsb && (prev_lsb - lsb) >= max_poc_lsb / 2)
            msb64 = (int64_t)prev_msb + max_poc_lsb;
        else if (lsb > prev_lsb && (lsb - prev_lsb) > max_poc_lsb / 2)
            msb64 = (int64_t)prev_msb - max_poc_lsb;
        else
            msb64 = prev_msb;
        const int64_t poc64 = msb64 + lsb;
        if (msb64 < INT_MIN || msb64 > INT_MAX
            || poc64 < INT_MIN || poc64 > INT_MAX)
            return H264_ERR_OVERFLOW;
        const int msb = (int)msb64;
        slice->poc_msb = msb;
        slice->poc_lsb = lsb;
        slice->poc = (int)poc64;
        slice->top_field_order_cnt = slice->poc;
        slice->bottom_field_order_cnt = slice->poc;
        if (slice->nal_ref_idc != 0) {
            dec->prev_poc_msb = msb;
            dec->prev_poc_lsb = lsb;
        }
        dec->prev_frame_num = slice->frame_num;
        dec->prev_frame_num_offset = 0;
    } else if (sps->pic_order_cnt_type == 1) {
        int frame_num_offset;
        if (slice->frame_num < dec->prev_frame_num) {
            if (dec->prev_frame_num_offset > INT_MAX - dec->max_frame_num)
                return H264_ERR_OVERFLOW;
            frame_num_offset = dec->prev_frame_num_offset + dec->max_frame_num;
        } else {
            frame_num_offset = dec->prev_frame_num_offset;
        }
        int64_t abs_frame_num = 0;
        if (sps->num_ref_frames_in_pic_order_cnt_cycle != 0)
            abs_frame_num = (int64_t)frame_num_offset + slice->frame_num;
        int64_t expected_poc = 0;
        if (abs_frame_num > 0) {
            const int cycle = sps->num_ref_frames_in_pic_order_cnt_cycle;
            const int64_t cycle_cnt = (abs_frame_num - 1) / cycle;
            const int in_cycle = (int)((abs_frame_num - 1) % cycle);
            int64_t sum = 0;
            for (int i = 0; i < cycle; ++i)
                sum += sps->offset_for_ref_frame[i];
            expected_poc = cycle_cnt * sum;
            for (int i = 0; i < in_cycle; ++i)
                expected_poc += sps->offset_for_ref_frame[i];
        }
        if (slice->nal_ref_idc == 0)
            expected_poc += sps->offset_for_non_ref_pic;
        const int64_t top64 = expected_poc + slice->delta_pic_order_cnt[0];
        const int64_t bottom64 = top64 + sps->offset_for_top_to_bottom_field
                               + slice->delta_pic_order_cnt[1];
        if (top64 < INT_MIN || top64 > INT_MAX
            || bottom64 < INT_MIN || bottom64 > INT_MAX)
            return H264_ERR_OVERFLOW;
        const int top = (int)top64;
        const int bottom = (int)bottom64;
        slice->top_field_order_cnt = top;
        slice->bottom_field_order_cnt = bottom;
        slice->poc = top < bottom ? top : bottom;
        slice->poc_msb = 0;
        slice->poc_lsb = slice->pic_order_cnt_lsb;
        dec->prev_frame_num = slice->frame_num;
        dec->prev_frame_num_offset = frame_num_offset;
    } else {
        int frame_num_offset;
        if (slice->frame_num < dec->prev_frame_num) {
            if (dec->prev_frame_num_offset > INT_MAX - dec->max_frame_num)
                return H264_ERR_OVERFLOW;
            frame_num_offset = dec->prev_frame_num_offset + dec->max_frame_num;
        } else {
            frame_num_offset = dec->prev_frame_num_offset;
        }
        const int64_t temp_poc64 = 2 * ((int64_t)frame_num_offset
                                      + slice->frame_num)
                                 - (slice->nal_ref_idc == 0 ? 1 : 0);
        if (temp_poc64 < INT_MIN || temp_poc64 > INT_MAX)
            return H264_ERR_OVERFLOW;
        const int temp_poc = (int)temp_poc64;
        slice->poc = temp_poc;
        slice->top_field_order_cnt = temp_poc;
        slice->bottom_field_order_cnt = temp_poc;
        slice->poc_msb = 0;
        slice->poc_lsb = 0;
        dec->prev_frame_num = slice->frame_num;
        dec->prev_frame_num_offset = frame_num_offset;
    }

    /* 8.2.4.1: update PicNum and LongTermPicNum for the current picture. */
    for (int i = 0; i < dec->num_refs; ++i) {
        H264Ref *ref = &dec->refs[i];
        if (ref->long_term) {
            ref->long_term_pic_num = ref->long_term_frame_idx;
        } else {
            ref->frame_num_wrap = ref->frame_num > slice->frame_num
                ? ref->frame_num - dec->max_frame_num : ref->frame_num;
            ref->pic_num = ref->frame_num_wrap;
        }
    }
    return H264_OK;
}

int h264_build_picture(H264Dec *dec, const H264Slice *slice, VASurfaceID current,
                       VAPictureParameterBufferH264 *out)
{
    const H264Pps *pps = &dec->pps[slice->pps_id];
    const H264Sps *sps = &dec->sps[pps->sps_id];
    if (!pps->valid || !sps->valid)
        return H264_ERR_MISSING;
    memset(out, 0, sizeof(*out));
    fill_va_pic(&out->CurrPic, current, slice->frame_num,
                slice->nal_ref_idc ? VA_PICTURE_H264_SHORT_TERM_REFERENCE : 0,
                slice->top_field_order_cnt, slice->bottom_field_order_cnt);
    for (int i = 0; i < dec->num_refs && i < H264_MAX_REFS; ++i)
        fill_ref_va_pic(&out->ReferenceFrames[i], &dec->refs[i]);
    for (int i = dec->num_refs; i < H264_MAX_REFS; ++i)
        fill_invalid_va_pic(&out->ReferenceFrames[i]);

    out->picture_width_in_mbs_minus1 = (uint16_t)sps->pic_width_in_mbs_minus1;
    out->picture_height_in_mbs_minus1 = (uint16_t)sps->pic_height_in_map_units_minus1;
    out->bit_depth_luma_minus8 = (uint8_t)sps->bit_depth_luma_minus8;
    out->bit_depth_chroma_minus8 = (uint8_t)sps->bit_depth_chroma_minus8;
    out->num_ref_frames = (uint8_t)sps->max_num_ref_frames;
    out->seq_fields.bits.chroma_format_idc = (uint32_t)sps->chroma_format_idc;
    out->seq_fields.bits.residual_colour_transform_flag =
        (uint32_t)sps->separate_colour_plane_flag;
    out->seq_fields.bits.gaps_in_frame_num_value_allowed_flag =
        (uint32_t)sps->gaps_in_frame_num_value_allowed_flag;
    out->seq_fields.bits.frame_mbs_only_flag = (uint32_t)sps->frame_mbs_only_flag;
    out->seq_fields.bits.mb_adaptive_frame_field_flag =
        (uint32_t)sps->mb_adaptive_frame_field_flag;
    out->seq_fields.bits.direct_8x8_inference_flag =
        (uint32_t)sps->direct_8x8_inference_flag;
    out->seq_fields.bits.MinLumaBiPredSize8x8 = sps->level_idc >= 31 ? 1u : 0u;
    out->seq_fields.bits.log2_max_frame_num_minus4 =
        (uint32_t)(sps->log2_max_frame_num - 4);
    out->seq_fields.bits.pic_order_cnt_type = (uint32_t)sps->pic_order_cnt_type;
    out->seq_fields.bits.log2_max_pic_order_cnt_lsb_minus4 =
        (uint32_t)(sps->log2_max_pic_order_cnt_lsb - 4);
    out->seq_fields.bits.delta_pic_order_always_zero_flag =
        (uint32_t)sps->delta_pic_order_always_zero_flag;
    /* FMO fields stay zero from the memset above. Streams that signal slice
     * groups are refused during PPS parsing. */
    out->pic_init_qp_minus26 = (int8_t)pps->pic_init_qp_minus26;
    out->pic_init_qs_minus26 = (int8_t)pps->pic_init_qs_minus26;
    out->chroma_qp_index_offset = (int8_t)pps->chroma_qp_index_offset;
    out->second_chroma_qp_index_offset = (int8_t)pps->second_chroma_qp_index_offset;
    out->pic_fields.bits.entropy_coding_mode_flag =
        (uint32_t)pps->entropy_coding_mode_flag;
    out->pic_fields.bits.weighted_pred_flag = (uint32_t)pps->weighted_pred_flag;
    out->pic_fields.bits.weighted_bipred_idc = (uint32_t)pps->weighted_bipred_idc;
    out->pic_fields.bits.transform_8x8_mode_flag =
        (uint32_t)pps->transform_8x8_mode_flag;
    out->pic_fields.bits.field_pic_flag = 0;
    out->pic_fields.bits.constrained_intra_pred_flag =
        (uint32_t)pps->constrained_intra_pred_flag;
    out->pic_fields.bits.pic_order_present_flag =
        (uint32_t)pps->bottom_field_pic_order_in_frame_present_flag;
    out->pic_fields.bits.deblocking_filter_control_present_flag =
        (uint32_t)pps->deblocking_filter_control_present_flag;
    out->pic_fields.bits.redundant_pic_cnt_present_flag =
        (uint32_t)pps->redundant_pic_cnt_present_flag;
    out->pic_fields.bits.reference_pic_flag =
        slice->nal_ref_idc != 0 ? 1u : 0u;
    out->frame_num = (uint16_t)slice->frame_num;
    return H264_OK;
}

/* Build one reference list following 8.2.4.2 and 8.2.4.3. */
static int build_ref_list(const H264Dec *dec, const H264Slice *slice, int list1,
                          const H264Ref *out[H264_MAX_ACTIVE_REFS], int *out_count)
{
    const H264Pps *pps = &dec->pps[slice->pps_id];
    const int slice_type_nos = slice->slice_type % 5;
    const int active = list1 ? slice->num_ref_idx_l1_active_minus1
                             : slice->num_ref_idx_l0_active_minus1;
    const int wanted = active + 1;

    const H264Ref *initial[H264_MAX_REFS];
    int count = 0;
    if (slice_type_nos == 0 || slice_type_nos == 3) { /* P, SP */
        if (!list1) {
            /* Short-term descending PicNum, then long-term ascending. */
            for (int i = 0; i < dec->num_refs; ++i) {
                if (!dec->refs[i].long_term)
                    initial[count++] = &dec->refs[i];
            }
            for (int a = 0; a < count; ++a) {
                for (int b = a + 1; b < count; ++b) {
                    if (initial[b]->pic_num > initial[a]->pic_num) {
                        const H264Ref *tmp = initial[a];
                        initial[a] = initial[b];
                        initial[b] = tmp;
                    }
                }
            }
            for (int i = 0; i < dec->num_refs; ++i) {
                if (dec->refs[i].long_term)
                    initial[count++] = &dec->refs[i];
            }
            /* Sort only the long-term tail by ascending LongTermPicNum. */
            int short_count = 0;
            for (int i = 0; i < dec->num_refs; ++i)
                if (!dec->refs[i].long_term)
                    ++short_count;
            for (int a = short_count; a < count; ++a) {
                for (int b = a + 1; b < count; ++b) {
                    if (initial[b]->long_term_pic_num < initial[a]->long_term_pic_num) {
                        const H264Ref *tmp = initial[a];
                        initial[a] = initial[b];
                        initial[b] = tmp;
                    }
                }
            }
        } else {
            return H264_ERR_DATA;
        }
    } else if (slice_type_nos == 1) { /* B */
        const int cur_poc = slice->poc;
        if (!list1) {
            for (int i = 0; i < dec->num_refs; ++i)
                if (!dec->refs[i].long_term && dec->refs[i].poc < cur_poc)
                    initial[count++] = &dec->refs[i];
            for (int a = 0; a < count; ++a)
                for (int b = a + 1; b < count; ++b)
                    if (initial[b]->poc > initial[a]->poc) {
                        const H264Ref *tmp = initial[a];
                        initial[a] = initial[b];
                        initial[b] = tmp;
                    }
            const int before = count;
            for (int i = 0; i < dec->num_refs; ++i)
                if (!dec->refs[i].long_term && dec->refs[i].poc >= cur_poc)
                    initial[count++] = &dec->refs[i];
            for (int a = before; a < count; ++a)
                for (int b = a + 1; b < count; ++b)
                    if (initial[b]->poc < initial[a]->poc) {
                        const H264Ref *tmp = initial[a];
                        initial[a] = initial[b];
                        initial[b] = tmp;
                    }
        } else {
            for (int i = 0; i < dec->num_refs; ++i)
                if (!dec->refs[i].long_term && dec->refs[i].poc >= cur_poc)
                    initial[count++] = &dec->refs[i];
            for (int a = 0; a < count; ++a)
                for (int b = a + 1; b < count; ++b)
                    if (initial[b]->poc < initial[a]->poc) {
                        const H264Ref *tmp = initial[a];
                        initial[a] = initial[b];
                        initial[b] = tmp;
                    }
            const int before = count;
            for (int i = 0; i < dec->num_refs; ++i)
                if (!dec->refs[i].long_term && dec->refs[i].poc < cur_poc)
                    initial[count++] = &dec->refs[i];
            for (int a = before; a < count; ++a)
                for (int b = a + 1; b < count; ++b)
                    if (initial[b]->poc > initial[a]->poc) {
                        const H264Ref *tmp = initial[a];
                        initial[a] = initial[b];
                        initial[b] = tmp;
                    }
        }
        /* Long-term ascending. */
        const int short_count = count;
        for (int i = 0; i < dec->num_refs; ++i)
            if (dec->refs[i].long_term)
                initial[count++] = &dec->refs[i];
        for (int a = short_count; a < count; ++a)
            for (int b = a + 1; b < count; ++b)
                if (initial[b]->long_term_pic_num < initial[a]->long_term_pic_num) {
                    const H264Ref *tmp = initial[a];
                    initial[a] = initial[b];
                    initial[b] = tmp;
                }
    } else {
        *out_count = 0;
        return H264_OK;
    }

    if (count > wanted)
        count = wanted;

    const H264Ref *list[H264_MAX_ACTIVE_REFS];
    for (int i = 0; i < count; ++i)
        list[i] = initial[i];

    const int mod_flag = list1 ? slice->ref_pic_list_modification_flag_l1
                               : slice->ref_pic_list_modification_flag_l0;
    const H264RefMod *mods = list1 ? slice->mods_l1 : slice->mods_l0;
    const int num_mods = list1 ? slice->num_mods_l1 : slice->num_mods_l0;
    int list_len = count;
    if (mod_flag) {
        int pic_num_lx_pred = slice->frame_num;
        int ref_idx = 0;
        const int max_pic_num = dec->max_frame_num;
        for (int m = 0; m < num_mods; ++m) {
            const H264RefMod *mod = &mods[m];
            if (mod->idc == 3)
                break;
            int found = -1;
            if (mod->idc == 0 || mod->idc == 1) {
                const int abs_diff = mod->abs_diff_pic_num_minus1 + 1;
                int no_wrap;
                if (mod->idc == 0) {
                    no_wrap = pic_num_lx_pred - abs_diff;
                    if (no_wrap < 0)
                        no_wrap += max_pic_num;
                } else {
                    no_wrap = pic_num_lx_pred + abs_diff;
                    if (no_wrap >= max_pic_num)
                        no_wrap -= max_pic_num;
                }
                pic_num_lx_pred = no_wrap;
                const int pic_num_lx = no_wrap > slice->frame_num
                    ? no_wrap - max_pic_num : no_wrap;
                for (int i = 0; i < list_len; ++i) {
                    if (!list[i]->long_term && list[i]->pic_num == pic_num_lx) {
                        found = i;
                        break;
                    }
                }
            } else if (mod->idc == 2) {
                for (int i = 0; i < list_len; ++i) {
                    if (list[i]->long_term
                        && list[i]->long_term_pic_num == mod->long_term_pic_num) {
                        found = i;
                        break;
                    }
                }
            } else {
                return H264_ERR_DATA;
            }
            if (found < 0)
                return H264_ERR_DATA;
            if (ref_idx >= H264_MAX_ACTIVE_REFS || list_len >= H264_MAX_ACTIVE_REFS)
                return H264_ERR_UNSUPPORTED;
            const H264Ref *handle = list[found];
            for (int i = list_len; i > ref_idx; --i)
                list[i] = list[i - 1];
            list[ref_idx] = handle;
            ++list_len;
            ++ref_idx;
            /* Remove duplicates of the inserted picture after ref_idx. */
            int write = ref_idx;
            for (int read = ref_idx; read < list_len; ++read) {
                bool duplicate;
                if (mod->idc == 2)
                    duplicate = list[read]->long_term
                        && list[read]->long_term_pic_num == mod->long_term_pic_num;
                else {
                    /* The inserted picture's identity is list[ref_idx - 1]. */
                    duplicate = list[read] == list[ref_idx - 1];
                }
                if (!duplicate) {
                    list[write++] = list[read];
                }
            }
            list_len = write;
            if (list_len > wanted)
                list_len = wanted;
        }
    }
    for (int i = 0; i < list_len; ++i)
        out[i] = list[i];
    *out_count = list_len;
    (void)pps;
    return H264_OK;
}

int h264_build_slice(H264Dec *dec, const H264Slice *slice,
                     VASliceParameterBufferH264 *out)
{
    const H264Pps *pps = &dec->pps[slice->pps_id];
    const int slice_type_nos = slice->slice_type % 5;
    memset(out, 0, sizeof(*out));
    out->slice_data_size = (uint32_t)slice->nal_size;
    out->slice_data_offset = 0;
    out->slice_data_flag = VA_SLICE_DATA_FLAG_ALL;
    out->slice_data_bit_offset = (uint16_t)slice->slice_data_bit_offset;
    out->first_mb_in_slice = (uint16_t)slice->first_mb_in_slice;
    out->slice_type = (uint8_t)slice_type_nos;
    out->direct_spatial_mv_pred_flag = (uint8_t)slice->direct_spatial_mv_pred_flag;
    out->num_ref_idx_l0_active_minus1 = (uint8_t)slice->num_ref_idx_l0_active_minus1;
    out->num_ref_idx_l1_active_minus1 = (uint8_t)slice->num_ref_idx_l1_active_minus1;
    out->cabac_init_idc = (uint8_t)slice->cabac_init_idc;
    out->slice_qp_delta = (int8_t)slice->slice_qp_delta;
    out->disable_deblocking_filter_idc = (uint8_t)slice->disable_deblocking_filter_idc;
    out->slice_alpha_c0_offset_div2 = (int8_t)slice->slice_alpha_c0_offset_div2;
    out->slice_beta_offset_div2 = (int8_t)slice->slice_beta_offset_div2;

    const H264Ref *list0[H264_MAX_ACTIVE_REFS];
    const H264Ref *list1[H264_MAX_ACTIVE_REFS];
    int count0 = 0, count1 = 0;
    const int result0 = build_ref_list(dec, slice, 0, list0, &count0);
    if (result0 != H264_OK)
        return result0;
    if (slice_type_nos == 1) {
        const int result1 = build_ref_list(dec, slice, 1, list1, &count1);
        if (result1 != H264_OK)
            return result1;
        /* 8.2.4.2.3: identical B lists swap their first two entries. */
        if (count0 > 1 && count0 == count1) {
            bool same = true;
            for (int i = 0; i < count0; ++i) {
                if (list0[i] != list1[i]) {
                    same = false;
                    break;
                }
            }
            if (same) {
                const H264Ref *tmp = list1[0];
                list1[0] = list1[1];
                list1[1] = tmp;
            }
        }
    }
    for (int i = 0; i < count0 && i < H264_MAX_ACTIVE_REFS; ++i)
        fill_ref_va_pic(&out->RefPicList0[i], list0[i]);
    for (int i = count0; i < H264_MAX_ACTIVE_REFS; ++i)
        fill_invalid_va_pic(&out->RefPicList0[i]);
    for (int i = 0; i < count1 && i < H264_MAX_ACTIVE_REFS; ++i)
        fill_ref_va_pic(&out->RefPicList1[i], list1[i]);
    for (int i = count1; i < H264_MAX_ACTIVE_REFS; ++i)
        fill_invalid_va_pic(&out->RefPicList1[i]);

    const bool fill_l0 = pps->weighted_pred_flag
        && (slice_type_nos == 0 || slice_type_nos == 3);
    const bool fill_both = pps->weighted_bipred_idc == 1 && slice_type_nos == 1;
    if (fill_l0 || fill_both) {
        out->luma_log2_weight_denom = (uint8_t)slice->luma_log2_weight_denom;
        out->chroma_log2_weight_denom = (uint8_t)slice->chroma_log2_weight_denom;
        out->luma_weight_l0_flag = 1;
        for (int i = 0; i <= slice->num_ref_idx_l0_active_minus1
                        && i < H264_MAX_ACTIVE_REFS; ++i) {
            out->luma_weight_l0[i] = (int16_t)slice->luma_weight_l0[i];
            out->luma_offset_l0[i] = (int16_t)slice->luma_offset_l0[i];
        }
        out->chroma_weight_l0_flag = 1;
        for (int i = 0; i <= slice->num_ref_idx_l0_active_minus1
                        && i < H264_MAX_ACTIVE_REFS; ++i) {
            for (int j = 0; j < 2; ++j) {
                out->chroma_weight_l0[i][j] = (int16_t)slice->chroma_weight_l0[i][j];
                out->chroma_offset_l0[i][j] = (int16_t)slice->chroma_offset_l0[i][j];
            }
        }
    }
    if (fill_both) {
        out->luma_weight_l1_flag = 1;
        for (int i = 0; i <= slice->num_ref_idx_l1_active_minus1
                        && i < H264_MAX_ACTIVE_REFS; ++i) {
            out->luma_weight_l1[i] = (int16_t)slice->luma_weight_l1[i];
            out->luma_offset_l1[i] = (int16_t)slice->luma_offset_l1[i];
        }
        out->chroma_weight_l1_flag = 1;
        for (int i = 0; i <= slice->num_ref_idx_l1_active_minus1
                        && i < H264_MAX_ACTIVE_REFS; ++i) {
            for (int j = 0; j < 2; ++j) {
                out->chroma_weight_l1[i][j] = (int16_t)slice->chroma_weight_l1[i][j];
                out->chroma_offset_l1[i][j] = (int16_t)slice->chroma_offset_l1[i][j];
            }
        }
    }
    return H264_OK;
}

int h264_build_iq_matrix(VAIQMatrixBufferH264 *out)
{
    memset(out, 0, sizeof(*out));
    /* Streams that signal scaling lists are refused during SPS parsing, so
     * every admitted stream has no scaling lists. FFmpeg's software decoder
     * infers flat matrices in that case, and the nvidia VLD driver applies
     * the supplied buffer verbatim, so flat matrices reproduce the oracle.
     * Sending the Table 7-2 defaults instead produced frames that did not
     * match the independent NV12 oracle. */
    memset(out->ScalingList4x4, 16, sizeof(out->ScalingList4x4));
    memset(out->ScalingList8x8, 16, sizeof(out->ScalingList8x8));
    return H264_OK;
}

int h264_end_picture(H264Dec *dec, H264Slice *slice, VASurfaceID current)
{
    const H264Pps *pps = &dec->pps[slice->pps_id];
    const H264Sps *sps = &dec->sps[pps->sps_id];
    if (!pps->valid || !sps->valid)
        return H264_ERR_MISSING;

    if (slice->nal_unit_type == 5) {
        clear_refs(dec);
        dec->max_long_term_frame_idx = -1;
        if (slice->long_term_reference_flag) {
            const int result = add_ref(dec, current, slice->frame_num, slice->poc, 1, 0);
            if (result != H264_OK)
                return result;
            dec->max_long_term_frame_idx = 0;
        } else {
            const int result = add_ref(dec, current, slice->frame_num, slice->poc, 0, -1);
            if (result != H264_OK)
                return result;
        }
        return H264_OK;
    }

    if (slice->nal_ref_idc == 0)
        return H264_OK;

    int cur_frame_num = slice->frame_num;
    int cur_poc = slice->poc;
    int cur_long_term = 0;
    int cur_long_term_idx = -1;

    if (slice->adaptive_ref_pic_marking_mode_flag) {
        for (int m = 0; m < slice->num_mmco; ++m) {
            const H264Mmco *mmco = &slice->mmco[m];
            if (mmco->op == 0)
                break;
            if (mmco->op == 1) {
                const int pic_num_x = cur_frame_num
                    - (mmco->difference_of_pic_nums_minus1 + 1);
                const int index = find_short_term(dec, pic_num_x);
                if (index < 0)
                    return H264_ERR_DATA;
                remove_ref(dec, index);
            } else if (mmco->op == 2) {
                const int index = find_long_term(dec, mmco->long_term_pic_num);
                if (index < 0)
                    return H264_ERR_DATA;
                remove_ref(dec, index);
            } else if (mmco->op == 3) {
                const int pic_num_x = cur_frame_num
                    - (mmco->difference_of_pic_nums_minus1 + 1);
                const int index = find_short_term(dec, pic_num_x);
                if (index < 0)
                    return H264_ERR_DATA;
                const int result = mark_long_term(dec, index, mmco->long_term_frame_idx);
                if (result != H264_OK)
                    return result;
            } else if (mmco->op == 4) {
                dec->max_long_term_frame_idx = mmco->max_long_term_frame_idx_plus1 - 1;
                for (int i = 0; i < dec->num_refs; ++i) {
                    if (dec->refs[i].long_term
                        && dec->refs[i].long_term_frame_idx
                            > dec->max_long_term_frame_idx) {
                        remove_ref(dec, i--);
                    }
                }
            } else if (mmco->op == 5) {
                clear_refs(dec);
                dec->max_long_term_frame_idx = -1;
                cur_frame_num = 0;
                cur_poc = 0;
            } else if (mmco->op == 6) {
                cur_long_term = 1;
                cur_long_term_idx = mmco->long_term_frame_idx;
                for (int i = 0; i < dec->num_refs; ++i) {
                    if (dec->refs[i].long_term
                        && dec->refs[i].long_term_frame_idx == cur_long_term_idx) {
                        remove_ref(dec, i--);
                    }
                }
            } else {
                return H264_ERR_DATA;
            }
        }
    } else {
        const int max_refs = sps->max_num_ref_frames > 0 ? sps->max_num_ref_frames : 1;
        while (dec->num_refs >= max_refs) {
            int oldest = -1;
            for (int i = 0; i < dec->num_refs; ++i) {
                if (dec->refs[i].long_term)
                    continue;
                if (oldest < 0
                    || dec->refs[i].frame_num_wrap < dec->refs[oldest].frame_num_wrap)
                    oldest = i;
            }
            if (oldest < 0)
                break;
            remove_ref(dec, oldest);
        }
    }

    return add_ref(dec, current, cur_frame_num, cur_poc, cur_long_term,
                   cur_long_term_idx);
}

int h264_dpb_surfaces(const H264Dec *dec, VASurfaceID *out, int capacity)
{
    int count = 0;
    for (int i = 0; i < dec->num_refs && count < capacity; ++i)
        out[count++] = dec->refs[i].surface;
    return count;
}

int h264_visible_size(const H264Dec *dec, int pps_id, int *coded_width,
                      int *coded_height, int *width, int *height)
{
    if (pps_id < 0 || pps_id >= H264_MAX_PPS || !dec->pps[pps_id].valid)
        return H264_ERR_MISSING;
    const H264Sps *sps = &dec->sps[dec->pps[pps_id].sps_id];
    if (!sps->valid)
        return H264_ERR_MISSING;
    *coded_width = sps->coded_width;
    *coded_height = sps->coded_height;
    *width = sps->width;
    *height = sps->height;
    return H264_OK;
}
