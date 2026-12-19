/* HEVC parser and VA-API VLD descriptor builder for the Linux native video
 * backend.
 *
 * Scope of this backend:
 *   - HEVC Main, 4:2:0, 8-bit, progressive, one slice segment per picture.
 *   - Explicit short-term RPS in the slice header, plus SPS-defined sets.
 *   - WPP entry points, SAO, temporal MVP and weighted prediction for P.
 *   - Refuses tiles, scaling lists, PCM, long-term references, dependent
 *     slice segments, inter-RPS prediction and >8-bit or non-4:2:0 input with
 *     a named negative status. No silent approximation.
 */
#ifndef OCELLI_VA_HEVC_H
#define OCELLI_VA_HEVC_H

#include <stddef.h>
#include <stdint.h>
#include <va/va.h>
#include <va/va_dec_hevc.h>

#define HEVC_MAX_SPS 16
#define HEVC_MAX_PPS 64
#define HEVC_MAX_DPB 16
#define HEVC_MAX_RPS 32
#define HEVC_MAX_ENTRY 128

enum {
    HEVC_OK = 0,
    HEVC_ERR_DATA = -1,
    HEVC_ERR_UNSUPPORTED = -2,
    HEVC_ERR_MISSING = -3,
    HEVC_ERR_MEMORY = -4,
    HEVC_ERR_OVERFLOW = -5,
};

typedef struct {
    int num_negative_pics;
    int num_positive_pics;
    int delta_poc_s0[HEVC_MAX_RPS];      /* absolute negative delta */
    int used_s0[HEVC_MAX_RPS];
    int delta_poc_s1[HEVC_MAX_RPS];      /* absolute positive delta */
    int used_s1[HEVC_MAX_RPS];
} HevcStRps;

typedef struct {
    int valid;
    int profile_idc;
    int level_idc;
    int max_sub_layers_minus1;
    int chroma_format_idc;
    int separate_colour_plane_flag;
    int width;
    int height;
    int conformance_window_flag;
    int conf_win_left_offset;
    int conf_win_right_offset;
    int conf_win_top_offset;
    int conf_win_bottom_offset;
    int visible_width;
    int visible_height;
    int bit_depth_luma_minus8;
    int bit_depth_chroma_minus8;
    int log2_max_pic_order_cnt_lsb_minus4;
    int max_dec_pic_buffering_minus1;
    int max_num_reorder_pics;
    int log2_min_luma_coding_block_size_minus3;
    int log2_diff_max_min_luma_coding_block_size;
    int log2_min_luma_transform_block_size_minus2;
    int log2_diff_max_min_luma_transform_block_size;
    int max_transform_hierarchy_depth_inter;
    int max_transform_hierarchy_depth_intra;
    int scaling_list_enabled_flag;
    int amp_enabled_flag;
    int sample_adaptive_offset_enabled_flag;
    int pcm_enabled_flag;
    int pcm_sample_bit_depth_luma_minus1;
    int pcm_sample_bit_depth_chroma_minus1;
    int log2_min_pcm_luma_coding_block_size_minus3;
    int log2_diff_max_min_pcm_luma_coding_block_size;
    int pcm_loop_filter_disabled_flag;
    int num_short_term_ref_pic_sets;
    HevcStRps short_term_rps[HEVC_MAX_RPS];
    int long_term_ref_pics_present_flag;
    int num_long_term_ref_pics_sps;
    int sps_temporal_mvp_enabled_flag;
    int strong_intra_smoothing_enabled_flag;
    int log2_max_poc_lsb;
    int max_poc_lsb;
    int pic_width_in_ctbs_y;
    int pic_height_in_ctbs_y;
    int pic_size_in_ctbs_y;
} HevcSps;

typedef struct {
    int valid;
    int pps_id;
    int sps_id;
    int dependent_slice_segments_enabled_flag;
    int output_flag_present_flag;
    int num_extra_slice_header_bits;
    int sign_data_hiding_enabled_flag;
    int cabac_init_present_flag;
    int num_ref_idx_l0_default_active_minus1;
    int num_ref_idx_l1_default_active_minus1;
    int init_qp_minus26;
    int constrained_intra_pred_flag;
    int transform_skip_enabled_flag;
    int cu_qp_delta_enabled_flag;
    int diff_cu_qp_delta_depth;
    int pps_cb_qp_offset;
    int pps_cr_qp_offset;
    int pps_slice_chroma_qp_offsets_present_flag;
    int weighted_pred_flag;
    int weighted_bipred_flag;
    int transquant_bypass_enabled_flag;
    int tiles_enabled_flag;
    int entropy_coding_sync_enabled_flag;
    int pps_loop_filter_across_slices_enabled_flag;
    int loop_filter_across_tiles_enabled_flag;
    int deblocking_filter_control_present_flag;
    int deblocking_filter_override_enabled_flag;
    int pps_disable_deblocking_filter_flag;
    int pps_beta_offset_div2;
    int pps_tc_offset_div2;
    int pps_scaling_list_data_present_flag;
    int lists_modification_present_flag;
    int log2_parallel_merge_level_minus2;
    int slice_segment_header_extension_present_flag;
} HevcPps;

typedef struct {
    int nal_type;
    int temporal_id;
    int pps_id;
    int first_slice_segment_in_pic_flag;
    int no_output_of_prior_pics_flag;
    int slice_type;                      /* 0 = B, 1 = P, 2 = I */
    int poc_lsb;
    int poc;
    int poc_msb;
    int short_term_ref_pic_set_sps_flag;
    int short_term_ref_pic_set_idx;
    int st_rps_bits;
    HevcStRps rps;
    int temporal_mvp_enabled_flag;
    int sao_luma_flag;
    int sao_chroma_flag;
    int num_ref_idx_active_override_flag;
    int num_ref_idx_l0_active_minus1;
    int num_ref_idx_l1_active_minus1;
    int mvd_l1_zero_flag;
    int cabac_init_flag;
    int collocated_from_l0_flag;
    int collocated_ref_idx;
    int five_minus_max_num_merge_cand;
    int slice_qp_delta;
    int slice_cb_qp_offset;
    int slice_cr_qp_offset;
    int deblocking_filter_override_flag;
    int deblocking_filter_disabled_flag;
    int beta_offset_div2;
    int tc_offset_div2;
    int loop_filter_across_slices_enabled_flag;
    int num_entry_point_offsets;
    int offset_len_minus1;
    int entry_point_offset_minus1[HEVC_MAX_ENTRY];
    int slice_data_byte_offset;
    int num_emu_prevn_bytes;
    int nal_size;
    const uint8_t *nal_ptr;
    int luma_log2_weight_denom;
    int delta_chroma_log2_weight_denom;
    int luma_weight_l0_flag[15];
    int chroma_weight_l0_flag[15];
    int delta_luma_weight_l0[15];
    int luma_offset_l0[15];
    int delta_chroma_weight_l0[15][2];
    int delta_chroma_offset_l0[15][2];
    int luma_weight_l1_flag[15];
    int chroma_weight_l1_flag[15];
    int delta_luma_weight_l1[15];
    int luma_offset_l1[15];
    int delta_chroma_weight_l1[15][2];
    int delta_chroma_offset_l1[15][2];
} HevcSlice;

typedef struct {
    VASurfaceID surface;
    int poc;
    int reference;                       /* 1 = short-term, 2 = long-term */
} HevcDpbEntry;

typedef struct {
    HevcSps sps[HEVC_MAX_SPS];
    HevcPps pps[HEVC_MAX_PPS];
    HevcDpbEntry dpb[HEVC_MAX_DPB];
    int num_dpb;
    int prev_poc_lsb;
    int prev_poc_msb;
    int seen_picture;
    /* Per-picture RPS lists, in spec order. */
    int st_before_poc[HEVC_MAX_RPS];
    int num_st_before;
    int st_after_poc[HEVC_MAX_RPS];
    int num_st_after;
    int lt_curr_poc[HEVC_MAX_RPS];
    int num_lt_curr;
} HevcDec;

HevcDec *hevc_new(void);
void hevc_free(HevcDec *dec);

int hevc_parse_vps(HevcDec *dec, const uint8_t *nal, size_t length);
int hevc_parse_sps(HevcDec *dec, const uint8_t *nal, size_t length);
int hevc_parse_pps(HevcDec *dec, const uint8_t *nal, size_t length);
int hevc_parse_slice(HevcDec *dec, const uint8_t *nal, size_t length, HevcSlice *slice);

int hevc_begin_picture(HevcDec *dec, HevcSlice *slice);
int hevc_build_picture(HevcDec *dec, const HevcSlice *slice, VASurfaceID current,
                       VAPictureParameterBufferHEVC *out);
int hevc_build_slice(HevcDec *dec, const HevcSlice *slice,
                     VASliceParameterBufferHEVC *out);
int hevc_end_picture(HevcDec *dec, const HevcSlice *slice, VASurfaceID current);

int hevc_dpb_surfaces(const HevcDec *dec, VASurfaceID *out, int capacity);
int hevc_visible_size(const HevcDec *dec, int pps_id, int *coded_width,
                      int *coded_height, int *width, int *height);

#endif /* OCELLI_VA_HEVC_H */
