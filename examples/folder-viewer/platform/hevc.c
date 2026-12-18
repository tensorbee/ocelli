/* HEVC parser and VA-API VLD descriptor builder for the Linux native video
 * backend.
 * Syntax references: ITU-T Rec. H.265 (04/2024), clauses 7.3 and 8.3.
 */
#include "hevc.h"
#include "bitreader.h"

#include <limits.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

static int nal_header(const uint8_t *nal, size_t length, int *nal_type,
                      int *temporal_id)
{
    if (length < 2)
        return HEVC_ERR_DATA;
    if ((nal[0] & 0x80u) != 0)
        return HEVC_ERR_DATA;
    *nal_type = (nal[0] >> 1) & 0x3f;
    const int layer_id = (int)(((nal[0] & 0x01u) << 5) | (nal[1] >> 3));
    if (layer_id != 0)
        return HEVC_ERR_UNSUPPORTED;
    *temporal_id = nal[1] & 0x07u;
    if (*temporal_id == 0)
        return HEVC_ERR_DATA;
    --*temporal_id;
    return HEVC_OK;
}

HevcDec *hevc_new(void)
{
    return calloc(1, sizeof(HevcDec));
}

void hevc_free(HevcDec *dec)
{
    free(dec);
}

/* profile_tier_level() for the general layer, and sub-layers when present. */
static int parse_profile_tier_level(BitReader *br, int max_sub_layers_minus1,
                                    int *profile_idc, int *level_idc)
{
    (void)br_u(br, 2); /* general_profile_space */
    (void)br_u(br, 1); /* general_tier_flag */
    const int pidc = (int)br_u(br, 5);
    *profile_idc = pidc;
    br_skip(br, 32);   /* general_profile_compatibility_flag[] */
    br_skip(br, 4);    /* progressive, interlaced, non-packed, frame-only */
    br_skip(br, 43);   /* constraint or reserved flags */
    br_skip(br, 1);    /* inbld flag or reserved bit */
    *level_idc = (int)br_u(br, 8);
    if (!br_ok(br))
        return HEVC_ERR_DATA;
    if (max_sub_layers_minus1 > 0) {
        int sub_profile[8] = {0};
        int sub_level[8] = {0};
        for (int i = 0; i < max_sub_layers_minus1; ++i) {
            sub_profile[i] = (int)br_u(br, 1);
            sub_level[i] = (int)br_u(br, 1);
        }
        for (int i = max_sub_layers_minus1; i < 8; ++i)
            (void)br_u(br, 2);
        for (int i = 0; i < max_sub_layers_minus1; ++i) {
            if (sub_profile[i]) {
                (void)br_u(br, 2);
                (void)br_u(br, 1);
                (void)br_u(br, 5);
                br_skip(br, 32);
                br_skip(br, 4);
                br_skip(br, 43);
                br_skip(br, 1);
            }
            if (sub_level[i])
                (void)br_u(br, 8);
        }
    }
    return br_ok(br) ? HEVC_OK : HEVC_ERR_DATA;
}

/* st_ref_pic_set(). Inter-RPS prediction is refused by name. */
static int parse_st_ref_pic_set(BitReader *br, HevcStRps *rps, int idx,
                                const HevcStRps *sets, int num_sets)
{
    (void)sets;
    (void)num_sets;
    if (idx != 0) {
        const int inter = (int)br_u(br, 1);
        if (!br_ok(br))
            return HEVC_ERR_DATA;
        if (inter)
            return HEVC_ERR_UNSUPPORTED; /* inter_ref_pic_set_prediction_flag */
    }
    const int nn = (int)br_ue(br);
    const int np = (int)br_ue(br);
    if (!br_ok(br))
        return HEVC_ERR_DATA;
    if (nn < 0 || np < 0 || nn > HEVC_MAX_RPS || np > HEVC_MAX_RPS
        || nn + np > HEVC_MAX_RPS)
        return HEVC_ERR_UNSUPPORTED;
    rps->num_negative_pics = nn;
    rps->num_positive_pics = np;
    int delta = 0;
    for (int i = 0; i < nn; ++i) {
        const uint32_t step = br_ue(br);
        if (!br_ok(br) || step > (1u << 24))
            return HEVC_ERR_DATA;
        delta -= (int)step + 1;
        rps->delta_poc_s0[i] = delta;
        rps->used_s0[i] = (int)br_u(br, 1);
    }
    delta = 0;
    for (int i = 0; i < np; ++i) {
        const uint32_t step = br_ue(br);
        if (!br_ok(br) || step > (1u << 24))
            return HEVC_ERR_DATA;
        delta += (int)step + 1;
        rps->delta_poc_s1[i] = delta;
        rps->used_s1[i] = (int)br_u(br, 1);
    }
    return br_ok(br) ? HEVC_OK : HEVC_ERR_DATA;
}

static int parse_sps(HevcDec *dec, BitReader *br)
{
    HevcSps sps;
    memset(&sps, 0, sizeof(sps));
    (void)br_u(br, 4); /* sps_video_parameter_set_id */
    sps.max_sub_layers_minus1 = (int)br_u(br, 3);
    if (!br_ok(br) || sps.max_sub_layers_minus1 > 6)
        return HEVC_ERR_DATA;
    (void)br_u(br, 1); /* sps_temporal_id_nesting_flag */
    int result = parse_profile_tier_level(br, sps.max_sub_layers_minus1,
                                          &sps.profile_idc, &sps.level_idc);
    if (result != HEVC_OK)
        return result;
    const int id = (int)br_ue(br);
    if (!br_ok(br) || id < 0 || id >= HEVC_MAX_SPS)
        return HEVC_ERR_DATA;
    sps.chroma_format_idc = (int)br_ue(br);
    if (!br_ok(br))
        return HEVC_ERR_DATA;
    if (sps.chroma_format_idc == 3) {
        sps.separate_colour_plane_flag = (int)br_u(br, 1);
        if (sps.separate_colour_plane_flag)
            return HEVC_ERR_UNSUPPORTED;
    }
    if (sps.chroma_format_idc != 1)
        return HEVC_ERR_UNSUPPORTED;
    sps.width = (int)br_ue(br);
    sps.height = (int)br_ue(br);
    if (!br_ok(br) || sps.width <= 0 || sps.height <= 0
        || sps.width > 16384 || sps.height > 16384)
        return HEVC_ERR_DATA;
    sps.conformance_window_flag = (int)br_u(br, 1);
    if (sps.conformance_window_flag) {
        sps.conf_win_left_offset = (int)br_ue(br);
        sps.conf_win_right_offset = (int)br_ue(br);
        sps.conf_win_top_offset = (int)br_ue(br);
        sps.conf_win_bottom_offset = (int)br_ue(br);
        if (!br_ok(br) || sps.conf_win_left_offset < 0
            || sps.conf_win_right_offset < 0 || sps.conf_win_top_offset < 0
            || sps.conf_win_bottom_offset < 0)
            return HEVC_ERR_DATA;
    }
    sps.bit_depth_luma_minus8 = (int)br_ue(br);
    sps.bit_depth_chroma_minus8 = (int)br_ue(br);
    if (!br_ok(br))
        return HEVC_ERR_DATA;
    if (sps.bit_depth_luma_minus8 != 0 || sps.bit_depth_chroma_minus8 != 0)
        return HEVC_ERR_UNSUPPORTED;
    sps.log2_max_pic_order_cnt_lsb_minus4 = (int)br_ue(br);
    if (!br_ok(br) || sps.log2_max_pic_order_cnt_lsb_minus4 < 0
        || sps.log2_max_pic_order_cnt_lsb_minus4 > 12)
        return HEVC_ERR_DATA;
    const int ordering_present = (int)br_u(br, 1);
    const int first_layer = ordering_present ? 0 : sps.max_sub_layers_minus1;
    for (int i = first_layer; i <= sps.max_sub_layers_minus1; ++i) {
        const int buffering = (int)br_ue(br);
        const int reorder = (int)br_ue(br);
        (void)br_ue(br); /* sps_max_latency_increase_plus1 */
        if (!br_ok(br) || buffering < 0 || buffering > 15
            || reorder < 0 || reorder > 15)
            return HEVC_ERR_DATA;
        if (i == sps.max_sub_layers_minus1) {
            sps.max_dec_pic_buffering_minus1 = buffering;
            sps.max_num_reorder_pics = reorder;
        }
    }
    sps.log2_min_luma_coding_block_size_minus3 = (int)br_ue(br);
    sps.log2_diff_max_min_luma_coding_block_size = (int)br_ue(br);
    sps.log2_min_luma_transform_block_size_minus2 = (int)br_ue(br);
    sps.log2_diff_max_min_luma_transform_block_size = (int)br_ue(br);
    sps.max_transform_hierarchy_depth_inter = (int)br_ue(br);
    sps.max_transform_hierarchy_depth_intra = (int)br_ue(br);
    if (!br_ok(br)
        || sps.log2_min_luma_coding_block_size_minus3 < 0
        || sps.log2_min_luma_coding_block_size_minus3 > 3
        || sps.log2_diff_max_min_luma_coding_block_size < 0
        || sps.log2_diff_max_min_luma_coding_block_size > 3
        || sps.log2_min_luma_coding_block_size_minus3
           + sps.log2_diff_max_min_luma_coding_block_size > 3
        || sps.log2_min_luma_transform_block_size_minus2 < 0
        || sps.log2_min_luma_transform_block_size_minus2 > 3
        || sps.log2_diff_max_min_luma_transform_block_size < 0
        || sps.log2_diff_max_min_luma_transform_block_size > 3
        || sps.log2_min_luma_transform_block_size_minus2
           + sps.log2_diff_max_min_luma_transform_block_size > 3
        || sps.max_transform_hierarchy_depth_inter < 0
        || sps.max_transform_hierarchy_depth_inter > 7
        || sps.max_transform_hierarchy_depth_intra < 0
        || sps.max_transform_hierarchy_depth_intra > 7)
        return HEVC_ERR_DATA;
    sps.scaling_list_enabled_flag = (int)br_u(br, 1);
    if (sps.scaling_list_enabled_flag) {
        const int present = (int)br_u(br, 1);
        if (!br_ok(br))
            return HEVC_ERR_DATA;
        if (present)
            return HEVC_ERR_UNSUPPORTED; /* scaling_list_data() */
    }
    sps.amp_enabled_flag = (int)br_u(br, 1);
    sps.sample_adaptive_offset_enabled_flag = (int)br_u(br, 1);
    sps.pcm_enabled_flag = (int)br_u(br, 1);
    if (!br_ok(br))
        return HEVC_ERR_DATA;
    if (sps.pcm_enabled_flag) {
        sps.pcm_sample_bit_depth_luma_minus1 = (int)br_u(br, 4);
        sps.pcm_sample_bit_depth_chroma_minus1 = (int)br_u(br, 4);
        sps.log2_min_pcm_luma_coding_block_size_minus3 = (int)br_ue(br);
        sps.log2_diff_max_min_pcm_luma_coding_block_size = (int)br_ue(br);
        sps.pcm_loop_filter_disabled_flag = (int)br_u(br, 1);
        return HEVC_ERR_UNSUPPORTED; /* PCM is refused by name */
    }
    sps.num_short_term_ref_pic_sets = (int)br_ue(br);
    if (!br_ok(br) || sps.num_short_term_ref_pic_sets < 0
        || sps.num_short_term_ref_pic_sets > HEVC_MAX_RPS)
        return HEVC_ERR_DATA;
    for (int i = 0; i < sps.num_short_term_ref_pic_sets; ++i) {
        result = parse_st_ref_pic_set(br, &sps.short_term_rps[i], i,
                                      sps.short_term_rps,
                                      sps.num_short_term_ref_pic_sets);
        if (result != HEVC_OK)
            return result;
    }
    sps.long_term_ref_pics_present_flag = (int)br_u(br, 1);
    if (!br_ok(br))
        return HEVC_ERR_DATA;
    if (sps.long_term_ref_pics_present_flag) {
        sps.num_long_term_ref_pics_sps = (int)br_ue(br);
        return HEVC_ERR_UNSUPPORTED; /* long-term references are refused */
    }
    sps.sps_temporal_mvp_enabled_flag = (int)br_u(br, 1);
    sps.strong_intra_smoothing_enabled_flag = (int)br_u(br, 1);
    if (!br_ok(br))
        return HEVC_ERR_DATA;

    sps.log2_max_poc_lsb = sps.log2_max_pic_order_cnt_lsb_minus4 + 4;
    sps.max_poc_lsb = 1 << sps.log2_max_poc_lsb;
    const int ctb_log2 = sps.log2_min_luma_coding_block_size_minus3 + 3
                       + sps.log2_diff_max_min_luma_coding_block_size;
    const int ctb = 1 << ctb_log2;
    sps.pic_width_in_ctbs_y = (sps.width + ctb - 1) / ctb;
    sps.pic_height_in_ctbs_y = (sps.height + ctb - 1) / ctb;
    sps.pic_size_in_ctbs_y = sps.pic_width_in_ctbs_y * sps.pic_height_in_ctbs_y;
    const int64_t visible_w = (int64_t)sps.width
        - 2 * ((int64_t)sps.conf_win_left_offset + sps.conf_win_right_offset);
    const int64_t visible_h = (int64_t)sps.height
        - 2 * ((int64_t)sps.conf_win_top_offset + sps.conf_win_bottom_offset);
    if (visible_w <= 0 || visible_h <= 0 || visible_w > INT_MAX
        || visible_h > INT_MAX)
        return HEVC_ERR_DATA;
    sps.visible_width = (int)visible_w;
    sps.visible_height = (int)visible_h;
    sps.valid = 1;
    dec->sps[id] = sps;
    return HEVC_OK;
}

static int parse_pps(HevcDec *dec, BitReader *br)
{
    HevcPps pps;
    memset(&pps, 0, sizeof(pps));
    pps.pps_id = (int)br_ue(br);
    pps.sps_id = (int)br_ue(br);
    if (!br_ok(br) || pps.pps_id < 0 || pps.pps_id >= HEVC_MAX_PPS
        || pps.sps_id < 0 || pps.sps_id >= HEVC_MAX_SPS)
        return HEVC_ERR_DATA;
    pps.dependent_slice_segments_enabled_flag = (int)br_u(br, 1);
    pps.output_flag_present_flag = (int)br_u(br, 1);
    pps.num_extra_slice_header_bits = (int)br_u(br, 3);
    pps.sign_data_hiding_enabled_flag = (int)br_u(br, 1);
    pps.cabac_init_present_flag = (int)br_u(br, 1);
    pps.num_ref_idx_l0_default_active_minus1 = (int)br_ue(br);
    pps.num_ref_idx_l1_default_active_minus1 = (int)br_ue(br);
    pps.init_qp_minus26 = br_se(br);
    pps.constrained_intra_pred_flag = (int)br_u(br, 1);
    pps.transform_skip_enabled_flag = (int)br_u(br, 1);
    pps.cu_qp_delta_enabled_flag = (int)br_u(br, 1);
    if (pps.cu_qp_delta_enabled_flag)
        pps.diff_cu_qp_delta_depth = (int)br_ue(br);
    pps.pps_cb_qp_offset = br_se(br);
    pps.pps_cr_qp_offset = br_se(br);
    pps.pps_slice_chroma_qp_offsets_present_flag = (int)br_u(br, 1);
    pps.weighted_pred_flag = (int)br_u(br, 1);
    pps.weighted_bipred_flag = (int)br_u(br, 1);
    pps.transquant_bypass_enabled_flag = (int)br_u(br, 1);
    pps.tiles_enabled_flag = (int)br_u(br, 1);
    pps.entropy_coding_sync_enabled_flag = (int)br_u(br, 1);
    if (!br_ok(br))
        return HEVC_ERR_DATA;
    if (pps.num_ref_idx_l0_default_active_minus1 < 0
        || pps.num_ref_idx_l0_default_active_minus1 > 14
        || pps.num_ref_idx_l1_default_active_minus1 < 0
        || pps.num_ref_idx_l1_default_active_minus1 > 14
        || pps.init_qp_minus26 < -26 || pps.init_qp_minus26 > 25
        || pps.diff_cu_qp_delta_depth < 0 || pps.diff_cu_qp_delta_depth > 3
        || pps.pps_cb_qp_offset < -12 || pps.pps_cb_qp_offset > 12
        || pps.pps_cr_qp_offset < -12 || pps.pps_cr_qp_offset > 12
        || pps.pps_beta_offset_div2 < -6 || pps.pps_beta_offset_div2 > 6
        || pps.pps_tc_offset_div2 < -6 || pps.pps_tc_offset_div2 > 6
        || pps.log2_parallel_merge_level_minus2 < 0
        || pps.log2_parallel_merge_level_minus2 > 4)
        return HEVC_ERR_DATA;
    if (pps.dependent_slice_segments_enabled_flag)
        return HEVC_ERR_UNSUPPORTED;
    if (pps.tiles_enabled_flag)
        return HEVC_ERR_UNSUPPORTED; /* tiles are refused by name */
    pps.loop_filter_across_tiles_enabled_flag = 0;
    pps.pps_loop_filter_across_slices_enabled_flag = (int)br_u(br, 1);
    pps.deblocking_filter_control_present_flag = (int)br_u(br, 1);
    if (pps.deblocking_filter_control_present_flag) {
        pps.deblocking_filter_override_enabled_flag = (int)br_u(br, 1);
        pps.pps_disable_deblocking_filter_flag = (int)br_u(br, 1);
        if (!pps.pps_disable_deblocking_filter_flag) {
            pps.pps_beta_offset_div2 = br_se(br);
            pps.pps_tc_offset_div2 = br_se(br);
        }
    }
    pps.pps_scaling_list_data_present_flag = (int)br_u(br, 1);
    if (!br_ok(br))
        return HEVC_ERR_DATA;
    if (pps.pps_scaling_list_data_present_flag)
        return HEVC_ERR_UNSUPPORTED; /* scaling_list_data() */
    pps.lists_modification_present_flag = (int)br_u(br, 1);
    if (!br_ok(br))
        return HEVC_ERR_DATA;
    if (pps.lists_modification_present_flag)
        return HEVC_ERR_UNSUPPORTED; /* ref_pic_lists_modification() */
    pps.log2_parallel_merge_level_minus2 = (int)br_ue(br);
    pps.slice_segment_header_extension_present_flag = (int)br_u(br, 1);
    if (!br_ok(br))
        return HEVC_ERR_DATA;
    if (pps.slice_segment_header_extension_present_flag)
        return HEVC_ERR_UNSUPPORTED;
    if (!dec->sps[pps.sps_id].valid)
        return HEVC_ERR_MISSING;
    pps.valid = 1;
    dec->pps[pps.pps_id] = pps;
    return HEVC_OK;
}

int hevc_parse_vps(HevcDec *dec, const uint8_t *nal, size_t length)
{
    (void)dec;
    int type, temporal_id;
    if (nal_header(nal, length, &type, &temporal_id) != HEVC_OK)
        return HEVC_ERR_DATA;
    (void)temporal_id;
    return type == 32 ? HEVC_OK : HEVC_ERR_DATA;
}

int hevc_parse_sps(HevcDec *dec, const uint8_t *nal, size_t length)
{
    int type, temporal_id;
    if (nal_header(nal, length, &type, &temporal_id) != HEVC_OK)
        return HEVC_ERR_DATA;
    (void)temporal_id;
    if (type != 33)
        return HEVC_ERR_DATA;
    uint8_t *rbsp = malloc(length);
    if (!rbsp)
        return HEVC_ERR_MEMORY;
    const size_t rbsp_len = rbsp_filter(nal + 2, length - 2, rbsp, length);
    if (rbsp_len == 0) {
        free(rbsp);
        return HEVC_ERR_DATA;
    }
    BitReader br;
    br_init(&br, rbsp, rbsp_len);
    const int result = parse_sps(dec, &br);
    free(rbsp);
    return result;
}

int hevc_parse_pps(HevcDec *dec, const uint8_t *nal, size_t length)
{
    int type, temporal_id;
    if (nal_header(nal, length, &type, &temporal_id) != HEVC_OK)
        return HEVC_ERR_DATA;
    (void)temporal_id;
    if (type != 34)
        return HEVC_ERR_DATA;
    uint8_t *rbsp = malloc(length);
    if (!rbsp)
        return HEVC_ERR_MEMORY;
    const size_t rbsp_len = rbsp_filter(nal + 2, length - 2, rbsp, length);
    if (rbsp_len == 0) {
        free(rbsp);
        return HEVC_ERR_DATA;
    }
    BitReader br;
    br_init(&br, rbsp, rbsp_len);
    const int result = parse_pps(dec, &br);
    free(rbsp);
    return result;
}

/* Count emulation prevention bytes in the first `deescaped_bytes` bytes of an
 * RBSP, scanning the original NAL payload. */
static int count_epb_prefix(const uint8_t *data, size_t length,
                            size_t deescaped_bytes)
{
    size_t produced = 0;
    unsigned zeros = 0;
    int epb = 0;
    for (size_t i = 0; i < length && produced < deescaped_bytes; ++i) {
        const uint8_t byte = data[i];
        if (zeros >= 2u && byte == 0x03u) {
            ++epb;
            zeros = 0;
            continue;
        }
        ++produced;
        if (byte == 0)
            ++zeros;
        else
            zeros = 0;
    }
    return produced == deescaped_bytes ? epb : -1;
}

static int parse_pred_weight_table(BitReader *br, HevcSlice *slice,
                                   const HevcSps *sps)
{
    slice->luma_log2_weight_denom = (int)br_ue(br);
    if (!br_ok(br) || slice->luma_log2_weight_denom > 7)
        return HEVC_ERR_DATA;
    int chroma_denom = slice->luma_log2_weight_denom;
    if (sps->chroma_format_idc != 0) {
        slice->delta_chroma_log2_weight_denom = br_se(br);
        chroma_denom += slice->delta_chroma_log2_weight_denom;
        if (!br_ok(br) || chroma_denom < 0 || chroma_denom > 7)
            return HEVC_ERR_DATA;
    }
    const int luma_denom = slice->luma_log2_weight_denom;
    const int l0 = slice->num_ref_idx_l0_active_minus1;
    for (int i = 0; i <= l0 && i < 15; ++i)
        slice->luma_weight_l0_flag[i] = (int)br_u(br, 1);
    if (sps->chroma_format_idc != 0)
        for (int i = 0; i <= l0 && i < 15; ++i)
            slice->chroma_weight_l0_flag[i] = (int)br_u(br, 1);
    for (int i = 0; i <= l0 && i < 15; ++i) {
        if (slice->luma_weight_l0_flag[i]) {
            slice->delta_luma_weight_l0[i] = br_se(br);
            slice->luma_offset_l0[i] = br_se(br);
            const int weight = (1 << luma_denom) + slice->delta_luma_weight_l0[i];
            if (weight < -128 || weight > 127)
                return HEVC_ERR_DATA;
        }
        if (sps->chroma_format_idc != 0 && slice->chroma_weight_l0_flag[i]) {
            for (int j = 0; j < 2; ++j) {
                slice->delta_chroma_weight_l0[i][j] = br_se(br);
                slice->delta_chroma_offset_l0[i][j] = br_se(br);
                const int weight = (1 << chroma_denom)
                                 + slice->delta_chroma_weight_l0[i][j];
                if (weight < -128 || weight > 127)
                    return HEVC_ERR_DATA;
            }
        }
    }
    if (slice->slice_type == 0) { /* B */
        const int l1 = slice->num_ref_idx_l1_active_minus1;
        for (int i = 0; i <= l1 && i < 15; ++i)
            slice->luma_weight_l1_flag[i] = (int)br_u(br, 1);
        if (sps->chroma_format_idc != 0)
            for (int i = 0; i <= l1 && i < 15; ++i)
                slice->chroma_weight_l1_flag[i] = (int)br_u(br, 1);
        for (int i = 0; i <= l1 && i < 15; ++i) {
            if (slice->luma_weight_l1_flag[i]) {
                slice->delta_luma_weight_l1[i] = br_se(br);
                slice->luma_offset_l1[i] = br_se(br);
                const int weight = (1 << luma_denom) + slice->delta_luma_weight_l1[i];
                if (weight < -128 || weight > 127)
                    return HEVC_ERR_DATA;
            }
            if (sps->chroma_format_idc != 0 && slice->chroma_weight_l1_flag[i]) {
                for (int j = 0; j < 2; ++j) {
                    slice->delta_chroma_weight_l1[i][j] = br_se(br);
                    slice->delta_chroma_offset_l1[i][j] = br_se(br);
                    const int weight = (1 << chroma_denom)
                                     + slice->delta_chroma_weight_l1[i][j];
                    if (weight < -128 || weight > 127)
                        return HEVC_ERR_DATA;
                }
            }
        }
    }
    return br_ok(br) ? HEVC_OK : HEVC_ERR_DATA;
}

int hevc_parse_slice(HevcDec *dec, const uint8_t *nal, size_t length,
                     HevcSlice *slice)
{
    int nal_type, temporal_id;
    if (nal_header(nal, length, &nal_type, &temporal_id) != HEVC_OK)
        return HEVC_ERR_DATA;
    if (nal_type > 31)
        return HEVC_ERR_DATA;
    if (nal_type >= 10 && nal_type <= 15)
        return HEVC_ERR_UNSUPPORTED;
    uint8_t *rbsp = malloc(length);
    if (!rbsp)
        return HEVC_ERR_MEMORY;
    const size_t rbsp_len = rbsp_filter(nal + 2, length - 2, rbsp, length);
    if (rbsp_len == 0) {
        free(rbsp);
        return HEVC_ERR_DATA;
    }
    BitReader br;
    br_init(&br, rbsp, rbsp_len);
    memset(slice, 0, sizeof(*slice));
    slice->nal_type = nal_type;
    slice->temporal_id = temporal_id;
    slice->nal_size = (int)length;
    slice->nal_ptr = nal;

    slice->first_slice_segment_in_pic_flag = (int)br_u(&br, 1);
    if (nal_type >= 16 && nal_type <= 23)
        slice->no_output_of_prior_pics_flag = (int)br_u(&br, 1);
    const int pps_id = (int)br_ue(&br);
    if (!br_ok(&br) || pps_id < 0 || pps_id >= HEVC_MAX_PPS)
        goto bad;
    if (!slice->first_slice_segment_in_pic_flag)
        goto unsupported; /* one slice segment per picture in this build */
    slice->pps_id = pps_id;
    const HevcPps *pps = &dec->pps[pps_id];
    if (!pps->valid)
        goto missing;
    const HevcSps *sps = &dec->sps[pps->sps_id];
    if (!sps->valid)
        goto missing;

    for (int i = 0; i < pps->num_extra_slice_header_bits; ++i)
        (void)br_u(&br, 1);
    slice->slice_type = (int)br_ue(&br);
    if (!br_ok(&br) || slice->slice_type > 2)
        goto bad;
    if (pps->output_flag_present_flag)
        (void)br_u(&br, 1); /* pic_output_flag */
    /* separate_colour_plane_flag is refused in the SPS. */

    const int is_idr = (nal_type == 19 || nal_type == 20);
    if (!is_idr) {
        slice->poc_lsb = (int)br_u(&br, (unsigned)sps->log2_max_poc_lsb);
        slice->short_term_ref_pic_set_sps_flag = (int)br_u(&br, 1);
        if (!br_ok(&br))
            goto bad;
        if (!slice->short_term_ref_pic_set_sps_flag) {
            const size_t before = br_bits_read(&br);
            const int result = parse_st_ref_pic_set(&br, &slice->rps,
                sps->num_short_term_ref_pic_sets, sps->short_term_rps,
                sps->num_short_term_ref_pic_sets);
            if (result != HEVC_OK) {
                free(rbsp);
                return result;
            }
            slice->st_rps_bits = (int)(br_bits_read(&br) - before);
        } else {
            if (sps->num_short_term_ref_pic_sets == 0)
                goto bad;
            int idx = 0;
            if (sps->num_short_term_ref_pic_sets > 1) {
                unsigned bits = 0;
                while ((1u << bits) < (unsigned)sps->num_short_term_ref_pic_sets)
                    ++bits;
                idx = (int)br_u(&br, bits);
            }
            if (idx < 0 || idx >= sps->num_short_term_ref_pic_sets)
                goto bad;
            slice->short_term_ref_pic_set_idx = idx;
            slice->rps = sps->short_term_rps[idx];
            slice->st_rps_bits = 0;
        }
        if (sps->long_term_ref_pics_present_flag)
            goto unsupported; /* long-term references are refused */
        if (sps->sps_temporal_mvp_enabled_flag)
            slice->temporal_mvp_enabled_flag = (int)br_u(&br, 1);
    }
    if (sps->sample_adaptive_offset_enabled_flag) {
        slice->sao_luma_flag = (int)br_u(&br, 1);
        slice->sao_chroma_flag = (int)br_u(&br, 1);
    }
    if (!br_ok(&br))
        goto bad;

    if (slice->slice_type != 2) { /* P or B */
        slice->num_ref_idx_active_override_flag = (int)br_u(&br, 1);
        if (slice->num_ref_idx_active_override_flag) {
            slice->num_ref_idx_l0_active_minus1 = (int)br_ue(&br);
            if (slice->slice_type == 0)
                slice->num_ref_idx_l1_active_minus1 = (int)br_ue(&br);
        } else {
            slice->num_ref_idx_l0_active_minus1 =
                pps->num_ref_idx_l0_default_active_minus1;
            slice->num_ref_idx_l1_active_minus1 =
                pps->num_ref_idx_l1_default_active_minus1;
        }
        if (!br_ok(&br) || slice->num_ref_idx_l0_active_minus1 < 0
            || slice->num_ref_idx_l0_active_minus1 > 14
            || slice->num_ref_idx_l1_active_minus1 < 0
            || slice->num_ref_idx_l1_active_minus1 > 14)
            goto bad;
        if (pps->lists_modification_present_flag)
            goto unsupported;
        if (slice->slice_type == 0)
            slice->mvd_l1_zero_flag = (int)br_u(&br, 1);
        if (pps->cabac_init_present_flag)
            slice->cabac_init_flag = (int)br_u(&br, 1);
        if (slice->temporal_mvp_enabled_flag) {
            if (slice->slice_type == 0)
                slice->collocated_from_l0_flag = (int)br_u(&br, 1);
            else
                slice->collocated_from_l0_flag = 1;
            const int n = slice->collocated_from_l0_flag
                ? slice->num_ref_idx_l0_active_minus1
                : slice->num_ref_idx_l1_active_minus1;
            if (n > 0) {
                slice->collocated_ref_idx = (int)br_ue(&br);
                if (!br_ok(&br) || slice->collocated_ref_idx < 0
                    || slice->collocated_ref_idx >= n)
                    goto bad;
            } else {
                slice->collocated_ref_idx = 0;
            }
        }
        if ((pps->weighted_pred_flag && slice->slice_type == 1)
            || (pps->weighted_bipred_flag && slice->slice_type == 0)) {
            const int result = parse_pred_weight_table(&br, slice, sps);
            if (result != HEVC_OK) {
                free(rbsp);
                return result;
            }
        }
        slice->five_minus_max_num_merge_cand = (int)br_ue(&br);
        if (!br_ok(&br) || slice->five_minus_max_num_merge_cand < 0
            || slice->five_minus_max_num_merge_cand > 4)
            goto bad;
    }
    slice->slice_qp_delta = br_se(&br);
    if (pps->pps_slice_chroma_qp_offsets_present_flag) {
        slice->slice_cb_qp_offset = br_se(&br);
        slice->slice_cr_qp_offset = br_se(&br);
    }
    if (!br_ok(&br))
        goto bad;
    {
        const int qp = 26 + pps->init_qp_minus26 + slice->slice_qp_delta;
        if (qp < 0 || qp > 51
            || slice->slice_cb_qp_offset < -12
            || slice->slice_cb_qp_offset > 12
            || slice->slice_cr_qp_offset < -12
            || slice->slice_cr_qp_offset > 12)
            goto bad;
    }
    if (pps->deblocking_filter_override_enabled_flag)
        slice->deblocking_filter_override_flag = (int)br_u(&br, 1);
    if (slice->deblocking_filter_override_flag) {
        slice->deblocking_filter_disabled_flag = (int)br_u(&br, 1);
        if (!slice->deblocking_filter_disabled_flag) {
            slice->beta_offset_div2 = br_se(&br);
            slice->tc_offset_div2 = br_se(&br);
            if (slice->beta_offset_div2 < -6 || slice->beta_offset_div2 > 6
                || slice->tc_offset_div2 < -6 || slice->tc_offset_div2 > 6)
                goto bad;
        }
    } else {
        slice->deblocking_filter_disabled_flag =
            pps->pps_disable_deblocking_filter_flag;
        slice->beta_offset_div2 = pps->pps_beta_offset_div2;
        slice->tc_offset_div2 = pps->pps_tc_offset_div2;
    }
    if (pps->pps_loop_filter_across_slices_enabled_flag
        && (slice->sao_luma_flag || slice->sao_chroma_flag
            || !slice->deblocking_filter_disabled_flag))
        slice->loop_filter_across_slices_enabled_flag = (int)br_u(&br, 1);
    if (!br_ok(&br))
        goto bad;

    if (pps->tiles_enabled_flag || pps->entropy_coding_sync_enabled_flag) {
        const int max = sps->pic_height_in_ctbs_y - 1;
        slice->num_entry_point_offsets = (int)br_ue(&br);
        if (!br_ok(&br) || slice->num_entry_point_offsets < 0
            || slice->num_entry_point_offsets > HEVC_MAX_ENTRY
            || (max >= 0 && slice->num_entry_point_offsets > max))
            goto bad;
        if (slice->num_entry_point_offsets > 0) {
            slice->offset_len_minus1 = (int)br_ue(&br);
            if (!br_ok(&br) || slice->offset_len_minus1 < 0
                || slice->offset_len_minus1 > 31)
                goto bad;
            for (int i = 0; i < slice->num_entry_point_offsets; ++i) {
                const uint32_t value =
                    br_u(&br, (unsigned)(slice->offset_len_minus1 + 1));
                if (value > 65535)
                    goto bad;
                slice->entry_point_offset_minus1[i] = (int)value;
            }
        }
    }
    if (pps->slice_segment_header_extension_present_flag)
        goto unsupported;
    /* byte_alignment() */
    (void)br_u(&br, 1);
    br_byte_align(&br);
    if (!br_ok(&br))
        goto bad;
    const size_t header_bytes = br_bits_read(&br) / 8u;
    if ((br_bits_read(&br) & 7u) != 0)
        goto bad;
    const int epb = count_epb_prefix(nal + 2, length - 2, header_bytes);
    if (epb < 0)
        goto bad;
    slice->slice_data_byte_offset = 2 + (int)header_bytes;
    slice->num_emu_prevn_bytes = epb;
    free(rbsp);
    return HEVC_OK;

missing:
    free(rbsp);
    return HEVC_ERR_MISSING;
unsupported:
    free(rbsp);
    return HEVC_ERR_UNSUPPORTED;
bad:
    free(rbsp);
    return HEVC_ERR_DATA;
}

static int find_dpb_by_poc(const HevcDec *dec, int poc)
{
    for (int i = 0; i < dec->num_dpb; ++i)
        if (dec->dpb[i].poc == poc)
            return i;
    return -1;
}

int hevc_begin_picture(HevcDec *dec, HevcSlice *slice)
{
    const HevcPps *pps = &dec->pps[slice->pps_id];
    const HevcSps *sps = &dec->sps[pps->sps_id];
    if (!pps->valid || !sps->valid)
        return HEVC_ERR_MISSING;

    const int is_idr = (slice->nal_type == 19 || slice->nal_type == 20);
    const int is_irap = (slice->nal_type >= 16 && slice->nal_type <= 23);
    const int is_ref = (slice->nal_type >= 16) || (slice->nal_type & 1);
    if (is_idr) {
        slice->poc_msb = 0;
        slice->poc = 0;
        dec->prev_poc_lsb = 0;
        dec->prev_poc_msb = 0;
    } else {
        const int lsb = slice->poc_lsb;
        int msb;
        if (is_irap && !dec->seen_picture) {
            msb = 0;
        } else {
            const int prev_msb = dec->prev_poc_msb;
            const int prev_lsb = dec->prev_poc_lsb;
            if (lsb < prev_lsb && (prev_lsb - lsb) >= sps->max_poc_lsb / 2)
                msb = prev_msb + sps->max_poc_lsb;
            else if (lsb > prev_lsb && (lsb - prev_lsb) > sps->max_poc_lsb / 2)
                msb = prev_msb - sps->max_poc_lsb;
            else
                msb = prev_msb;
        }
        slice->poc_msb = msb;
        slice->poc = msb + lsb;
        if (is_ref) {
            dec->prev_poc_lsb = lsb;
            dec->prev_poc_msb = msb;
        }
    }
    dec->seen_picture = 1;

    dec->num_st_before = 0;
    dec->num_st_after = 0;
    dec->num_lt_curr = 0;
    int keep[HEVC_MAX_RPS * 2];
    int num_keep = 0;
    if (!is_idr) {
        const HevcStRps *rps = &slice->rps;
        for (int i = 0; i < rps->num_negative_pics; ++i) {
            const int poc_ref = slice->poc + rps->delta_poc_s0[i];
            keep[num_keep++] = poc_ref;
            if (rps->used_s0[i]) {
                if (dec->num_st_before >= HEVC_MAX_RPS)
                    return HEVC_ERR_OVERFLOW;
                dec->st_before_poc[dec->num_st_before++] = poc_ref;
            }
        }
        for (int i = 0; i < rps->num_positive_pics; ++i) {
            const int poc_ref = slice->poc + rps->delta_poc_s1[i];
            keep[num_keep++] = poc_ref;
            if (rps->used_s1[i]) {
                if (dec->num_st_after >= HEVC_MAX_RPS)
                    return HEVC_ERR_OVERFLOW;
                dec->st_after_poc[dec->num_st_after++] = poc_ref;
            }
        }
    }

    int write = 0;
    for (int i = 0; i < dec->num_dpb; ++i) {
        int found = 0;
        for (int k = 0; k < num_keep; ++k) {
            if (dec->dpb[i].poc == keep[k]) {
                found = 1;
                break;
            }
        }
        if (found)
            dec->dpb[write++] = dec->dpb[i];
    }
    dec->num_dpb = write;

    for (int i = 0; i < dec->num_st_before; ++i)
        if (find_dpb_by_poc(dec, dec->st_before_poc[i]) < 0)
            return HEVC_ERR_MISSING;
    for (int i = 0; i < dec->num_st_after; ++i)
        if (find_dpb_by_poc(dec, dec->st_after_poc[i]) < 0)
            return HEVC_ERR_MISSING;
    return HEVC_OK;
}

static void fill_va_pic(VAPictureHEVC *pic, VASurfaceID surface, int poc,
                        uint32_t flags)
{
    memset(pic, 0, sizeof(*pic));
    pic->picture_id = surface;
    pic->pic_order_cnt = poc;
    pic->flags = flags;
}

static void fill_invalid_va_pic(VAPictureHEVC *pic)
{
    fill_va_pic(pic, VA_INVALID_SURFACE, 0, VA_PICTURE_HEVC_INVALID);
}

static uint32_t rps_flags(const HevcDec *dec, int poc)
{
    for (int i = 0; i < dec->num_st_before; ++i)
        if (dec->st_before_poc[i] == poc)
            return VA_PICTURE_HEVC_RPS_ST_CURR_BEFORE;
    for (int i = 0; i < dec->num_st_after; ++i)
        if (dec->st_after_poc[i] == poc)
            return VA_PICTURE_HEVC_RPS_ST_CURR_AFTER;
    for (int i = 0; i < dec->num_lt_curr; ++i)
        if (dec->lt_curr_poc[i] == poc)
            return VA_PICTURE_HEVC_RPS_LT_CURR;
    return 0;
}

int hevc_build_picture(HevcDec *dec, const HevcSlice *slice, VASurfaceID current,
                       VAPictureParameterBufferHEVC *out)
{
    const HevcPps *pps = &dec->pps[slice->pps_id];
    const HevcSps *sps = &dec->sps[pps->sps_id];
    if (!pps->valid || !sps->valid)
        return HEVC_ERR_MISSING;
    memset(out, 0, sizeof(*out));
    fill_va_pic(&out->CurrPic, current, slice->poc, 0);
    for (int i = 0; i < dec->num_dpb && i < 15; ++i) {
        const HevcDpbEntry *entry = &dec->dpb[i];
        uint32_t flags = rps_flags(dec, entry->poc);
        if (entry->reference == 2)
            flags |= VA_PICTURE_HEVC_LONG_TERM_REFERENCE;
        fill_va_pic(&out->ReferenceFrames[i], entry->surface, entry->poc, flags);
    }
    for (int i = dec->num_dpb; i < 15; ++i)
        fill_invalid_va_pic(&out->ReferenceFrames[i]);

    out->pic_width_in_luma_samples = (uint16_t)sps->width;
    out->pic_height_in_luma_samples = (uint16_t)sps->height;
    out->pic_fields.bits.chroma_format_idc = (uint32_t)sps->chroma_format_idc;
    out->pic_fields.bits.separate_colour_plane_flag =
        (uint32_t)sps->separate_colour_plane_flag;
    out->pic_fields.bits.pcm_enabled_flag = (uint32_t)sps->pcm_enabled_flag;
    out->pic_fields.bits.scaling_list_enabled_flag =
        (uint32_t)sps->scaling_list_enabled_flag;
    out->pic_fields.bits.transform_skip_enabled_flag =
        (uint32_t)pps->transform_skip_enabled_flag;
    out->pic_fields.bits.amp_enabled_flag = (uint32_t)sps->amp_enabled_flag;
    out->pic_fields.bits.strong_intra_smoothing_enabled_flag =
        (uint32_t)sps->strong_intra_smoothing_enabled_flag;
    out->pic_fields.bits.sign_data_hiding_enabled_flag =
        (uint32_t)pps->sign_data_hiding_enabled_flag;
    out->pic_fields.bits.constrained_intra_pred_flag =
        (uint32_t)pps->constrained_intra_pred_flag;
    out->pic_fields.bits.cu_qp_delta_enabled_flag =
        (uint32_t)pps->cu_qp_delta_enabled_flag;
    out->pic_fields.bits.weighted_pred_flag = (uint32_t)pps->weighted_pred_flag;
    out->pic_fields.bits.weighted_bipred_flag = (uint32_t)pps->weighted_bipred_flag;
    out->pic_fields.bits.transquant_bypass_enabled_flag =
        (uint32_t)pps->transquant_bypass_enabled_flag;
    out->pic_fields.bits.tiles_enabled_flag = (uint32_t)pps->tiles_enabled_flag;
    out->pic_fields.bits.entropy_coding_sync_enabled_flag =
        (uint32_t)pps->entropy_coding_sync_enabled_flag;
    out->pic_fields.bits.pps_loop_filter_across_slices_enabled_flag =
        (uint32_t)pps->pps_loop_filter_across_slices_enabled_flag;
    out->pic_fields.bits.loop_filter_across_tiles_enabled_flag =
        (uint32_t)pps->loop_filter_across_tiles_enabled_flag;
    out->pic_fields.bits.pcm_loop_filter_disabled_flag =
        (uint32_t)sps->pcm_loop_filter_disabled_flag;
    /* FFmpeg and GStreamer leave these two false. */
    out->pic_fields.bits.NoPicReorderingFlag = 0;
    out->pic_fields.bits.NoBiPredFlag = 0;

    out->sps_max_dec_pic_buffering_minus1 =
        (uint8_t)sps->max_dec_pic_buffering_minus1;
    out->bit_depth_luma_minus8 = (uint8_t)sps->bit_depth_luma_minus8;
    out->bit_depth_chroma_minus8 = (uint8_t)sps->bit_depth_chroma_minus8;
    out->pcm_sample_bit_depth_luma_minus1 =
        (uint8_t)sps->pcm_sample_bit_depth_luma_minus1;
    out->pcm_sample_bit_depth_chroma_minus1 =
        (uint8_t)sps->pcm_sample_bit_depth_chroma_minus1;
    out->log2_min_luma_coding_block_size_minus3 =
        (uint8_t)sps->log2_min_luma_coding_block_size_minus3;
    out->log2_diff_max_min_luma_coding_block_size =
        (uint8_t)sps->log2_diff_max_min_luma_coding_block_size;
    out->log2_min_transform_block_size_minus2 =
        (uint8_t)sps->log2_min_luma_transform_block_size_minus2;
    out->log2_diff_max_min_transform_block_size =
        (uint8_t)sps->log2_diff_max_min_luma_transform_block_size;
    out->log2_min_pcm_luma_coding_block_size_minus3 =
        (uint8_t)sps->log2_min_pcm_luma_coding_block_size_minus3;
    out->log2_diff_max_min_pcm_luma_coding_block_size =
        (uint8_t)sps->log2_diff_max_min_pcm_luma_coding_block_size;
    out->max_transform_hierarchy_depth_intra =
        (uint8_t)sps->max_transform_hierarchy_depth_intra;
    out->max_transform_hierarchy_depth_inter =
        (uint8_t)sps->max_transform_hierarchy_depth_inter;
    out->init_qp_minus26 = (int8_t)pps->init_qp_minus26;
    out->diff_cu_qp_delta_depth = (uint8_t)pps->diff_cu_qp_delta_depth;
    out->pps_cb_qp_offset = (int8_t)pps->pps_cb_qp_offset;
    out->pps_cr_qp_offset = (int8_t)pps->pps_cr_qp_offset;
    out->log2_parallel_merge_level_minus2 =
        (uint8_t)pps->log2_parallel_merge_level_minus2;
    out->num_tile_columns_minus1 = 0;
    out->num_tile_rows_minus1 = 0;

    out->slice_parsing_fields.bits.lists_modification_present_flag =
        (uint32_t)pps->lists_modification_present_flag;
    out->slice_parsing_fields.bits.long_term_ref_pics_present_flag =
        (uint32_t)sps->long_term_ref_pics_present_flag;
    out->slice_parsing_fields.bits.sps_temporal_mvp_enabled_flag =
        (uint32_t)sps->sps_temporal_mvp_enabled_flag;
    out->slice_parsing_fields.bits.cabac_init_present_flag =
        (uint32_t)pps->cabac_init_present_flag;
    out->slice_parsing_fields.bits.output_flag_present_flag =
        (uint32_t)pps->output_flag_present_flag;
    out->slice_parsing_fields.bits.dependent_slice_segments_enabled_flag =
        (uint32_t)pps->dependent_slice_segments_enabled_flag;
    out->slice_parsing_fields.bits.pps_slice_chroma_qp_offsets_present_flag =
        (uint32_t)pps->pps_slice_chroma_qp_offsets_present_flag;
    out->slice_parsing_fields.bits.sample_adaptive_offset_enabled_flag =
        (uint32_t)sps->sample_adaptive_offset_enabled_flag;
    out->slice_parsing_fields.bits.deblocking_filter_override_enabled_flag =
        (uint32_t)pps->deblocking_filter_override_enabled_flag;
    out->slice_parsing_fields.bits.pps_disable_deblocking_filter_flag =
        (uint32_t)pps->pps_disable_deblocking_filter_flag;
    out->slice_parsing_fields.bits.slice_segment_header_extension_present_flag =
        (uint32_t)pps->slice_segment_header_extension_present_flag;
    out->slice_parsing_fields.bits.RapPicFlag =
        (uint32_t)(slice->nal_type >= 16 && slice->nal_type <= 23);
    out->slice_parsing_fields.bits.IdrPicFlag =
        (uint32_t)(slice->nal_type == 19 || slice->nal_type == 20);
    out->slice_parsing_fields.bits.IntraPicFlag =
        (uint32_t)(slice->slice_type == 2);

    out->log2_max_pic_order_cnt_lsb_minus4 =
        (uint8_t)sps->log2_max_pic_order_cnt_lsb_minus4;
    out->num_short_term_ref_pic_sets = (uint8_t)sps->num_short_term_ref_pic_sets;
    out->num_long_term_ref_pic_sps = (uint8_t)sps->num_long_term_ref_pics_sps;
    out->num_ref_idx_l0_default_active_minus1 =
        (uint8_t)pps->num_ref_idx_l0_default_active_minus1;
    out->num_ref_idx_l1_default_active_minus1 =
        (uint8_t)pps->num_ref_idx_l1_default_active_minus1;
    out->pps_beta_offset_div2 = (int8_t)pps->pps_beta_offset_div2;
    out->pps_tc_offset_div2 = (int8_t)pps->pps_tc_offset_div2;
    out->num_extra_slice_header_bits = (uint8_t)pps->num_extra_slice_header_bits;
    out->st_rps_bits = (uint32_t)slice->st_rps_bits;
    return HEVC_OK;
}

/* Build the temporary reference list per 8.3.4 equations 8-8 and 8-10. */
static int build_ref_list(const HevcDec *dec, const HevcSlice *slice, int list1,
                          int *out_poc, int *out_count)
{
    const int active = list1 ? slice->num_ref_idx_l1_active_minus1
                             : slice->num_ref_idx_l0_active_minus1;
    const int wanted = active + 1;
    const int total_curr = dec->num_st_before + dec->num_st_after
                         + dec->num_lt_curr;
    if (total_curr > HEVC_MAX_RPS * 2)
        return HEVC_ERR_OVERFLOW;
    const int temp_len = wanted > total_curr ? wanted : total_curr;
    int temp[HEVC_MAX_RPS * 2];
    int t = 0;
    const int *first = list1 ? dec->st_after_poc : dec->st_before_poc;
    const int first_n = list1 ? dec->num_st_after : dec->num_st_before;
    const int *second = list1 ? dec->st_before_poc : dec->st_after_poc;
    const int second_n = list1 ? dec->num_st_before : dec->num_st_after;
    if (first_n == 0 && second_n == 0 && dec->num_lt_curr == 0) {
        *out_count = 0;
        return HEVC_OK;
    }
    while (t < temp_len) {
        const int before = t;
        for (int i = 0; i < first_n && t < temp_len; ++i)
            temp[t++] = first[i];
        for (int i = 0; i < second_n && t < temp_len; ++i)
            temp[t++] = second[i];
        for (int i = 0; i < dec->num_lt_curr && t < temp_len; ++i)
            temp[t++] = dec->lt_curr_poc[i];
        if (t == before)
            break;
    }
    *out_count = 0;
    for (int i = 0; i < wanted && i < t; ++i)
        out_poc[(*out_count)++] = temp[i];
    return HEVC_OK;
}

static int chroma_offset(const HevcSlice *slice, const HevcSps *sps,
                         int delta_weight, int delta_offset)
{
    const int half = 1 << (sps->bit_depth_chroma_minus8 + 7);
    const int log2 = slice->luma_log2_weight_denom
                   + slice->delta_chroma_log2_weight_denom;
    if (log2 < 0 || log2 > 7)
        return 0;
    const int weight = (1 << log2) + delta_weight;
    int64_t offset = (int64_t)half + delta_offset
                   - (((int64_t)half * weight) >> log2);
    if (offset < -half)
        offset = -half;
    if (offset > half - 1)
        offset = half - 1;
    return (int)offset;
}

int hevc_build_slice(HevcDec *dec, const HevcSlice *slice,
                     VASliceParameterBufferHEVC *out)
{
    const HevcPps *pps = &dec->pps[slice->pps_id];
    const HevcSps *sps = &dec->sps[pps->sps_id];
    if (!pps->valid || !sps->valid)
        return HEVC_ERR_MISSING;
    memset(out, 0, sizeof(*out));
    out->slice_data_size = (uint32_t)slice->nal_size;
    out->slice_data_offset = 0;
    out->slice_data_flag = VA_SLICE_DATA_FLAG_ALL;
    out->slice_data_byte_offset = (uint32_t)slice->slice_data_byte_offset;
    out->slice_segment_address = 0; /* one slice segment per picture */
    for (int l = 0; l < 2; ++l)
        for (int i = 0; i < 15; ++i)
            out->RefPicList[l][i] = 0xFF;
    if (slice->slice_type != 2) {
        int pocs0[HEVC_MAX_RPS];
        int pocs1[HEVC_MAX_RPS];
        int count0 = 0, count1 = 0;
        int result = build_ref_list(dec, slice, 0, pocs0, &count0);
        if (result != HEVC_OK)
            return result;
        for (int i = 0; i < count0 && i < 15; ++i) {
            const int dpb_index = find_dpb_by_poc(dec, pocs0[i]);
            out->RefPicList[0][i] = dpb_index < 0 ? 0xFF : (uint8_t)dpb_index;
        }
        if (slice->slice_type == 0) {
            result = build_ref_list(dec, slice, 1, pocs1, &count1);
            if (result != HEVC_OK)
                return result;
            for (int i = 0; i < count1 && i < 15; ++i) {
                const int dpb_index = find_dpb_by_poc(dec, pocs1[i]);
                out->RefPicList[1][i] = dpb_index < 0 ? 0xFF : (uint8_t)dpb_index;
            }
        }
    }
    out->LongSliceFlags.fields.LastSliceOfPic = 1;
    out->LongSliceFlags.fields.dependent_slice_segment_flag = 0;
    out->LongSliceFlags.fields.slice_type = (uint32_t)slice->slice_type;
    out->LongSliceFlags.fields.color_plane_id = 0;
    out->LongSliceFlags.fields.slice_sao_luma_flag = (uint32_t)slice->sao_luma_flag;
    out->LongSliceFlags.fields.slice_sao_chroma_flag =
        (uint32_t)slice->sao_chroma_flag;
    out->LongSliceFlags.fields.mvd_l1_zero_flag = (uint32_t)slice->mvd_l1_zero_flag;
    out->LongSliceFlags.fields.cabac_init_flag = (uint32_t)slice->cabac_init_flag;
    out->LongSliceFlags.fields.slice_temporal_mvp_enabled_flag =
        (uint32_t)slice->temporal_mvp_enabled_flag;
    out->LongSliceFlags.fields.slice_deblocking_filter_disabled_flag =
        (uint32_t)slice->deblocking_filter_disabled_flag;
    out->LongSliceFlags.fields.collocated_from_l0_flag =
        (uint32_t)slice->collocated_from_l0_flag;
    out->LongSliceFlags.fields.slice_loop_filter_across_slices_enabled_flag =
        (uint32_t)slice->loop_filter_across_slices_enabled_flag;
    out->collocated_ref_idx = slice->temporal_mvp_enabled_flag
        ? (uint8_t)slice->collocated_ref_idx : 0xFF;
    out->num_ref_idx_l0_active_minus1 =
        (uint8_t)slice->num_ref_idx_l0_active_minus1;
    out->num_ref_idx_l1_active_minus1 =
        (uint8_t)slice->num_ref_idx_l1_active_minus1;
    out->slice_qp_delta = (int8_t)slice->slice_qp_delta;
    out->slice_cb_qp_offset = (int8_t)slice->slice_cb_qp_offset;
    out->slice_cr_qp_offset = (int8_t)slice->slice_cr_qp_offset;
    out->slice_beta_offset_div2 = (int8_t)slice->beta_offset_div2;
    out->slice_tc_offset_div2 = (int8_t)slice->tc_offset_div2;
    out->luma_log2_weight_denom = (uint8_t)slice->luma_log2_weight_denom;
    out->delta_chroma_log2_weight_denom =
        (int8_t)slice->delta_chroma_log2_weight_denom;
    for (int i = 0; i < 15; ++i) {
        out->delta_luma_weight_l0[i] = (int8_t)slice->delta_luma_weight_l0[i];
        out->luma_offset_l0[i] = (int8_t)slice->luma_offset_l0[i];
        out->delta_luma_weight_l1[i] = (int8_t)slice->delta_luma_weight_l1[i];
        out->luma_offset_l1[i] = (int8_t)slice->luma_offset_l1[i];
        for (int j = 0; j < 2; ++j) {
            out->delta_chroma_weight_l0[i][j] =
                (int8_t)slice->delta_chroma_weight_l0[i][j];
            out->ChromaOffsetL0[i][j] = (int8_t)chroma_offset(slice, sps,
                slice->delta_chroma_weight_l0[i][j],
                slice->delta_chroma_offset_l0[i][j]);
            out->delta_chroma_weight_l1[i][j] =
                (int8_t)slice->delta_chroma_weight_l1[i][j];
            out->ChromaOffsetL1[i][j] = (int8_t)chroma_offset(slice, sps,
                slice->delta_chroma_weight_l1[i][j],
                slice->delta_chroma_offset_l1[i][j]);
        }
    }
    out->five_minus_max_num_merge_cand =
        (uint8_t)slice->five_minus_max_num_merge_cand;
    out->num_entry_point_offsets = (uint16_t)slice->num_entry_point_offsets;
    out->entry_offset_to_subset_array = 0;
    out->slice_data_num_emu_prevn_bytes =
        (uint16_t)slice->num_emu_prevn_bytes;
    return HEVC_OK;
}

int hevc_end_picture(HevcDec *dec, const HevcSlice *slice, VASurfaceID current)
{
    const int is_ref = (slice->nal_type >= 16) || (slice->nal_type & 1);
    if (!is_ref)
        return HEVC_OK;
    if (dec->num_dpb >= HEVC_MAX_DPB)
        return HEVC_ERR_OVERFLOW;
    dec->dpb[dec->num_dpb].surface = current;
    dec->dpb[dec->num_dpb].poc = slice->poc;
    dec->dpb[dec->num_dpb].reference = 1;
    ++dec->num_dpb;
    return HEVC_OK;
}

int hevc_dpb_surfaces(const HevcDec *dec, VASurfaceID *out, int capacity)
{
    int count = 0;
    for (int i = 0; i < dec->num_dpb && count < capacity; ++i)
        out[count++] = dec->dpb[i].surface;
    return count;
}

int hevc_visible_size(const HevcDec *dec, int pps_id, int *coded_width,
                      int *coded_height, int *width, int *height)
{
    if (pps_id < 0 || pps_id >= HEVC_MAX_PPS || !dec->pps[pps_id].valid)
        return HEVC_ERR_MISSING;
    const HevcSps *sps = &dec->sps[dec->pps[pps_id].sps_id];
    if (!sps->valid)
        return HEVC_ERR_MISSING;
    *coded_width = sps->width;
    *coded_height = sps->height;
    *width = sps->visible_width;
    *height = sps->visible_height;
    return HEVC_OK;
}
