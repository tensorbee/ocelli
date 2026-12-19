/* H.264 parser and VA-API VLD descriptor builder for the Linux native video
 * backend.
 *
 * Scope of this backend:
 *   - H.264 Main/High, 4:2:0, 8-bit, frame pictures only.
 *   - CAVLC and CABAC, weighted prediction, MMCO and sliding window marking.
 *   - Refuses interlaced, FMO, scaling lists, 4:4:4/4:2:2 and >8-bit input
 *     with a named negative status. No silent approximation.
 */
#ifndef OCELLI_VA_H264_H
#define OCELLI_VA_H264_H

#include <stddef.h>
#include <stdint.h>
#include <va/va.h>

#define H264_MAX_SPS 32
#define H264_MAX_PPS 256
#define H264_MAX_REFS 16
#define H264_MAX_MODS 64
#define H264_MAX_MMCO 64
#define H264_MAX_ACTIVE_REFS 32

enum {
    H264_OK = 0,
    H264_ERR_DATA = -1,
    H264_ERR_UNSUPPORTED = -2,
    H264_ERR_MISSING = -3,
    H264_ERR_MEMORY = -4,
    H264_ERR_OVERFLOW = -5,
};

typedef struct {
    int valid;
    int profile_idc;
    int level_idc;
    int chroma_format_idc;
    int separate_colour_plane_flag;
    int bit_depth_luma_minus8;
    int bit_depth_chroma_minus8;
    int log2_max_frame_num;              /* actual log2, not minus 4 */
    int pic_order_cnt_type;
    int log2_max_pic_order_cnt_lsb;      /* actual log2, not minus 4 */
    int delta_pic_order_always_zero_flag;
    int offset_for_non_ref_pic;
    int offset_for_top_to_bottom_field;
    int num_ref_frames_in_pic_order_cnt_cycle;
    int offset_for_ref_frame[256];
    int max_num_ref_frames;
    int gaps_in_frame_num_value_allowed_flag;
    int pic_width_in_mbs_minus1;
    int pic_height_in_map_units_minus1;
    int frame_mbs_only_flag;
    int mb_adaptive_frame_field_flag;
    int direct_8x8_inference_flag;
    int frame_crop_left;
    int frame_crop_right;
    int frame_crop_top;
    int frame_crop_bottom;
    int coded_width;
    int coded_height;
    int width;
    int height;
} H264Sps;

typedef struct {
    int valid;
    int pps_id;
    int sps_id;
    int entropy_coding_mode_flag;
    int bottom_field_pic_order_in_frame_present_flag;
    int num_slice_groups_minus1;
    int num_ref_idx_l0_default_active_minus1;
    int num_ref_idx_l1_default_active_minus1;
    int weighted_pred_flag;
    int weighted_bipred_idc;
    int pic_init_qp_minus26;
    int pic_init_qs_minus26;
    int chroma_qp_index_offset;
    int deblocking_filter_control_present_flag;
    int constrained_intra_pred_flag;
    int redundant_pic_cnt_present_flag;
    int transform_8x8_mode_flag;
    int second_chroma_qp_index_offset;
} H264Pps;

typedef struct {
    int idc;
    int abs_diff_pic_num_minus1;
    int long_term_pic_num;
} H264RefMod;

typedef struct {
    int op;
    int difference_of_pic_nums_minus1;
    int long_term_pic_num;
    int long_term_frame_idx;
    int max_long_term_frame_idx_plus1;
} H264Mmco;

typedef struct {
    int nal_ref_idc;
    int nal_unit_type;
    int first_mb_in_slice;
    int slice_type;                      /* raw 0..9 */
    int pps_id;
    int frame_num;
    int field_pic_flag;
    int bottom_field_flag;
    int idr_pic_id;
    int pic_order_cnt_lsb;
    int delta_pic_order_cnt_bottom;
    int delta_pic_order_cnt[2];
    int redundant_pic_cnt;
    int direct_spatial_mv_pred_flag;
    int num_ref_idx_active_override_flag;
    int num_ref_idx_l0_active_minus1;
    int num_ref_idx_l1_active_minus1;
    int ref_pic_list_modification_flag_l0;
    int ref_pic_list_modification_flag_l1;
    H264RefMod mods_l0[H264_MAX_MODS];
    H264RefMod mods_l1[H264_MAX_MODS];
    int num_mods_l0;
    int num_mods_l1;
    int luma_log2_weight_denom;
    int chroma_log2_weight_denom;
    int luma_weight_l0_flag[H264_MAX_ACTIVE_REFS];
    int chroma_weight_l0_flag[H264_MAX_ACTIVE_REFS];
    int luma_weight_l0[H264_MAX_ACTIVE_REFS];
    int luma_offset_l0[H264_MAX_ACTIVE_REFS];
    int chroma_weight_l0[H264_MAX_ACTIVE_REFS][2];
    int chroma_offset_l0[H264_MAX_ACTIVE_REFS][2];
    int luma_weight_l1_flag[H264_MAX_ACTIVE_REFS];
    int chroma_weight_l1_flag[H264_MAX_ACTIVE_REFS];
    int luma_weight_l1[H264_MAX_ACTIVE_REFS];
    int luma_offset_l1[H264_MAX_ACTIVE_REFS];
    int chroma_weight_l1[H264_MAX_ACTIVE_REFS][2];
    int chroma_offset_l1[H264_MAX_ACTIVE_REFS][2];
    int adaptive_ref_pic_marking_mode_flag;
    int long_term_reference_flag;
    int no_output_of_prior_pics_flag;
    H264Mmco mmco[H264_MAX_MMCO];
    int num_mmco;
    int cabac_init_idc;
    int slice_qp_delta;
    int disable_deblocking_filter_idc;
    int slice_alpha_c0_offset_div2;
    int slice_beta_offset_div2;
    int slice_data_bit_offset;
    int nal_size;
    const uint8_t *nal_ptr;
    int poc;
    int poc_msb;
    int poc_lsb;
    int top_field_order_cnt;
    int bottom_field_order_cnt;
} H264Slice;

typedef struct {
    VASurfaceID surface;
    int frame_num;
    int pic_num;
    int frame_num_wrap;
    int poc;
    int long_term;
    int long_term_frame_idx;
    int long_term_pic_num;
} H264Ref;

typedef struct {
    H264Sps sps[H264_MAX_SPS];
    H264Pps pps[H264_MAX_PPS];
    H264Ref refs[H264_MAX_REFS];
    int num_refs;
    int max_long_term_frame_idx;         /* -1 means no long-term indices */
    int prev_poc_msb;
    int prev_poc_lsb;
    int prev_frame_num;
    int prev_frame_num_offset;
    int max_frame_num;
} H264Dec;

H264Dec *h264_new(void);
void h264_free(H264Dec *dec);

int h264_parse_sps(H264Dec *dec, const uint8_t *nal, size_t length);
int h264_parse_pps(H264Dec *dec, const uint8_t *nal, size_t length);
int h264_parse_slice(H264Dec *dec, const uint8_t *nal, size_t length, H264Slice *slice);

int h264_begin_picture(H264Dec *dec, H264Slice *slice);
int h264_build_picture(H264Dec *dec, const H264Slice *slice, VASurfaceID current,
                       VAPictureParameterBufferH264 *out);
int h264_build_slice(H264Dec *dec, const H264Slice *slice,
                     VASliceParameterBufferH264 *out);
int h264_build_iq_matrix(VAIQMatrixBufferH264 *out);
int h264_end_picture(H264Dec *dec, H264Slice *slice, VASurfaceID current);

int h264_dpb_surfaces(const H264Dec *dec, VASurfaceID *out, int capacity);
int h264_visible_size(const H264Dec *dec, int pps_id, int *coded_width,
                      int *coded_height, int *width, int *height);

#endif /* OCELLI_VA_H264_H */
