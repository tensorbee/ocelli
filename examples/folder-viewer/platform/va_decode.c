/* Linux VA-API VLD backend for the folder viewer's private native video ABI.
 *
 * Ownership model:
 *   - The backend owns the VA display, config, context and every surface in
 *     the pool.
 *   - The decoder DPB marks reference surfaces. A reference surface is not
 *     recycled even when the caller releases its output handle.
 *   - The caller receives an opaque (generation, slot) handle. A stale
 *     release of an old generation cannot touch a reused surface.
 *   - copy_crop reads the decoded surface through a linear NV12 image and
 *     copies the validated visible crop into a tight NV12 buffer.
 *
 * The backend serializes every exported call. A viewer can hold more than one
 * source, and the VA display and its surface registry are process-wide.
 */
#include "va_decode.h"
#include "h264.h"
#include "hevc.h"

#include <fcntl.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <limits.h>
#include <string.h>
#include <unistd.h>
#include <va/va.h>
#include <va/va_drm.h>
#include <va/va_drmcommon.h>
#include <sys/mman.h>

/* The caller handle packs a 32-bit generation and a 32-bit slot. Supported
 * Linux builds are 64-bit; a 32-bit build would silently truncate the
 * generation. Refuse it at compile time rather than inventing a portable
 * layout the ABI does not carry. */
_Static_assert(sizeof(size_t) == 8,
               "the native video surface handle requires a 64-bit size_t");

#define VA_MAX_SURFACE_ID 4096
#define VA_MAX_SESSIONS 256
#define VA_MAX_BUFFERS 128
/* The current picture beyond the stream's reference/DPB count. */
#define VA_DEFAULT_POOL_EXTRA 1
#define VA_MAX_RENDER_NODES 64

typedef struct VaSession VaSession;

typedef struct {
    VASurfaceID id;
    VaSession *session;
    int index;
    int slot;
    int slot_valid;
    uint32_t generation;
    int in_use;
    int lease;
    int dpb_ref;
    int destroyed;
    int width;
    int height;
} VaSurface;

struct VaSession {
    VADisplay display;
    VAConfigID config;
    VAContextID context;
    int codec;
    int chroma_depth;
    int full_range;
    int nal_length_size;
    int coded_width;
    int coded_height;
    /* One surface's charged bytes, returned per submission. */
    int surface_bytes;
    /* Every live backing byte: pool surfaces plus the readback image. */
    int surface_bound;
    int pool_size;
    VaSurface *surfaces;
    VASurfaceID *surface_ids;
    H264Dec *h264;
    HevcDec *hevc;
    int failed;
    int display_ref;
    int surfaces_created;
    VABufferID buffers[VA_MAX_BUFFERS];
    int num_buffers;
    VAImage readback;
    int readback_valid;
    /* Process-wide handle slot and generation, so a stale submit or a
     * duplicate close cannot touch a freed session. */
    int slot;
    int registered;
    uint32_t generation;
};

static pthread_mutex_t g_lock = PTHREAD_MUTEX_INITIALIZER;
static VADisplay g_display;
static int g_display_users;
static int g_drm_fd = -1;
static VaSurface *g_surfaces[VA_MAX_SURFACE_ID];
static uint32_t g_generation;

typedef struct {
    VaSession *session;
    uint32_t generation;
} VaSessionSlot;

static VaSessionSlot g_sessions[VA_MAX_SESSIONS];
static uint32_t g_session_generation;

static int display_supports_profile(VADisplay display, VAProfile profile)
{
    const int max_profiles = vaMaxNumProfiles(display);
    if (max_profiles <= 0)
        return 0;
    VAProfile *profiles = calloc((size_t)max_profiles, sizeof(*profiles));
    if (!profiles)
        return 0;
    int num_profiles = 0;
    if (vaQueryConfigProfiles(display, profiles, &num_profiles) != VA_STATUS_SUCCESS) {
        free(profiles);
        return 0;
    }
    int supported = 0;
    for (int i = 0; i < num_profiles; ++i) {
        if (profiles[i] != profile)
            continue;
        const int max_entrypoints = vaMaxNumEntrypoints(display);
        if (max_entrypoints <= 0)
            break;
        VAEntrypoint *entrypoints = calloc((size_t)max_entrypoints,
                                           sizeof(*entrypoints));
        if (!entrypoints)
            break;
        int num_entrypoints = 0;
        if (vaQueryConfigEntrypoints(display, profile, entrypoints,
                                     &num_entrypoints) == VA_STATUS_SUCCESS) {
            for (int j = 0; j < num_entrypoints; ++j) {
                if (entrypoints[j] == VAEntrypointVLD) {
                    supported = 1;
                    break;
                }
            }
        }
        free(entrypoints);
        break;
    }
    free(profiles);
    return supported;
}

/* Returns 0 on success, 1 when no usable render node is available and 2 when
 * a node exists but does not advertise the requested profile. */
static int open_display_for_profile(VAProfile profile)
{
    if (g_display_users > 0) {
        if (!display_supports_profile(g_display, profile))
            return 2;
        ++g_display_users;
        return 0;
    }
    for (int node = 128; node < 128 + VA_MAX_RENDER_NODES; ++node) {
        char path[64];
        if (snprintf(path, sizeof(path), "/dev/dri/renderD%d", node) < 0)
            continue;
        const int fd = open(path, O_RDWR | O_CLOEXEC);
        if (fd < 0)
            continue;
        VADisplay display = vaGetDisplayDRM(fd);
        if (!display) {
            close(fd);
            continue;
        }
        int major = 0, minor = 0;
        if (vaInitialize(display, &major, &minor) != VA_STATUS_SUCCESS) {
            close(fd);
            continue;
        }
        if (!display_supports_profile(display, profile)) {
            vaTerminate(display);
            close(fd);
            continue;
        }
        g_display = display;
        g_drm_fd = fd;
        g_display_users = 1;
        return 0;
    }
    return 1;
}

static void close_display(void)
{
    if (g_display_users <= 0)
        return;
    --g_display_users;
    if (g_display_users == 0) {
        vaTerminate(g_display);
        g_display = NULL;
        close(g_drm_fd);
        g_drm_fd = -1;
    }
}

static VaSurface *surface_from_handle(size_t handle)
{
    const uint32_t index = (uint32_t)(handle & 0xffffffffu);
    const uint32_t generation = (uint32_t)(handle >> 32);
    if (index >= VA_MAX_SURFACE_ID)
        return NULL;
    VaSurface *surface = g_surfaces[index];
    if (!surface || surface->destroyed || surface->generation != generation)
        return NULL;
    return surface;
}

static size_t handle_from_surface(const VaSurface *surface)
{
    return ((size_t)surface->generation << 32) | (size_t)surface->slot;
}

/* A session handle is a process-wide slot and generation, never a pointer.
 * A stale submit or a duplicate close therefore finds no live session rather
 * than dereferencing freed storage. */
static VaSession *session_from_handle(size_t handle)
{
    const uint32_t slot = (uint32_t)(handle & 0xffffffffu);
    const uint32_t generation = (uint32_t)(handle >> 32);
    if (slot >= VA_MAX_SESSIONS)
        return NULL;
    const VaSessionSlot *entry = &g_sessions[slot];
    if (!entry->session || entry->generation != generation)
        return NULL;
    return entry->session;
}

static size_t handle_from_session(const VaSession *session)
{
    return ((size_t)session->generation << 32) | (size_t)session->slot;
}

static int add_buffer(VaSession *session, VABufferType type, unsigned size,
                      unsigned count, void *data)
{
    if (session->num_buffers >= VA_MAX_BUFFERS)
        return -1;
    VABufferID buffer = VA_INVALID_ID;
    const VAStatus status = vaCreateBuffer(session->display, session->context,
                                           type, size, count, data, &buffer);
    if (status != VA_STATUS_SUCCESS)
        return -1;
    session->buffers[session->num_buffers++] = buffer;
    return 0;
}

static void destroy_buffers(VaSession *session)
{
    for (int i = 0; i < session->num_buffers; ++i) {
        if (session->buffers[i] != VA_INVALID_ID)
            vaDestroyBuffer(session->display, session->buffers[i]);
        session->buffers[i] = VA_INVALID_ID;
    }
    session->num_buffers = 0;
}

static VaSurface *allocate_surface(VaSession *session)
{
    for (int i = 0; i < session->pool_size; ++i) {
        VaSurface *surface = &session->surfaces[i];
        if (!surface->in_use && surface->lease == 0 && !surface->dpb_ref
            && !surface->destroyed) {
            surface->in_use = 1;
            /* A process-wide counter, not a per-surface one. A closed
             * session's slot can be reused by a later session, and a stale
             * handle from the closed session must not match it. */
            surface->generation = ++g_generation;
            if (surface->generation == 0)
                surface->generation = ++g_generation;
            return surface;
        }
    }
    return NULL;
}

static void update_dpb_flags(VaSession *session)
{
    for (int i = 0; i < session->pool_size; ++i)
        session->surfaces[i].dpb_ref = 0;
    if (session->codec == 1) {
        VASurfaceID refs[H264_MAX_REFS];
        const int count = h264_dpb_surfaces(session->h264, refs, H264_MAX_REFS);
        for (int i = 0; i < count; ++i) {
            for (int j = 0; j < session->pool_size; ++j) {
                if (session->surfaces[j].id == refs[i]) {
                    session->surfaces[j].dpb_ref = 1;
                    break;
                }
            }
        }
    } else if (session->codec == 2) {
        VASurfaceID refs[HEVC_MAX_DPB];
        const int count = hevc_dpb_surfaces(session->hevc, refs, HEVC_MAX_DPB);
        for (int i = 0; i < count; ++i) {
            for (int j = 0; j < session->pool_size; ++j) {
                if (session->surfaces[j].id == refs[i]) {
                    session->surfaces[j].dpb_ref = 1;
                    break;
                }
            }
        }
    }
}

static void free_codec(VaSession *session)
{
    if (session->h264) {
        h264_free(session->h264);
        session->h264 = NULL;
    }
    if (session->hevc) {
        hevc_free(session->hevc);
        session->hevc = NULL;
    }
}

/* Release every object this session owns, in dependency order. Safe on a
 * partially opened session: every id and pointer starts invalid or NULL. */
static void destroy_session(VaSession *session)
{
    if (session->registered) {
        g_sessions[session->slot].session = NULL;
        g_sessions[session->slot].generation = 0;
        session->registered = 0;
    }
    if (session->readback_valid) {
        vaDestroyImage(session->display, session->readback.image_id);
        session->readback_valid = 0;
    }
    if (session->context != VA_INVALID_ID)
        vaDestroyContext(session->display, session->context);
    if (session->config != VA_INVALID_ID)
        vaDestroyConfig(session->display, session->config);
    if (session->surfaces) {
        for (int i = 0; i < session->pool_size; ++i) {
            if (session->surfaces[i].slot_valid)
                g_surfaces[session->surfaces[i].slot] = NULL;
        }
    }
    if (session->surfaces_created)
        vaDestroySurfaces(session->display, session->surface_ids, session->pool_size);
    free_codec(session);
    free(session->surfaces);
    free(session->surface_ids);
    if (session->display_ref) {
        close_display();
        session->display_ref = 0;
    }
    free(session);
}

static int map_status(int code)
{
    switch (code) {
    case 0: return VA_SHIM_OK;
    case -1: return VA_SHIM_BAD_DATA;
    case -2: return VA_SHIM_UNSUPPORTED;
    case -3: return VA_SHIM_BAD_DATA; /* missing parameter set */
    case -4: return VA_SHIM_ALLOC;
    case -5: return VA_SHIM_ALLOC;
    default: return VA_SHIM_BAD_DATA;
    }
}

/* Parse a length-prefixed NAL stream. The visitor returns non-zero to stop. */
typedef int (*NalVisitor)(const uint8_t *nal, size_t length, void *context);

static int iterate_nals(const uint8_t *data, size_t length, int nal_length_size,
                        NalVisitor visitor, void *context)
{
    size_t offset = 0;
    while (offset + (size_t)nal_length_size <= length) {
        uint32_t nal_len = 0;
        for (int i = 0; i < nal_length_size; ++i)
            nal_len = (nal_len << 8) | data[offset + i];
        offset += (size_t)nal_length_size;
        if (nal_len == 0 || nal_len > length - offset)
            return -1;
        if (visitor(data + offset, nal_len, context) != 0)
            return -1;
        offset += nal_len;
    }
    return offset == length ? 0 : -1;
}

/* H.264 submit. */
typedef struct {
    VaSession *session;
    H264Slice slices[32];
    int num_slices;
    int error;
} H264PacketContext;

static int h264_packet_nal(const uint8_t *nal, size_t length, void *context)
{
    H264PacketContext *packet = context;
    if (length == 0) {
        packet->error = H264_ERR_DATA;
        return -1;
    }
    const int type = nal[0] & 0x1f;
    int result;
    switch (type) {
    case 7:
        result = h264_parse_sps(packet->session->h264, nal, length);
        break;
    case 8:
        result = h264_parse_pps(packet->session->h264, nal, length);
        break;
    case 1:
    case 5:
        if (packet->num_slices >= 32) {
            packet->error = H264_ERR_UNSUPPORTED;
            return -1;
        }
        result = h264_parse_slice(packet->session->h264, nal, length,
                                  &packet->slices[packet->num_slices]);
        if (result == 0)
            ++packet->num_slices;
        break;
    case 6:  /* SEI */
    case 9:  /* access unit delimiter */
    case 10: /* end of sequence */
    case 11: /* end of stream */
    case 12: /* filler */
        return 0;
    default:
        packet->error = H264_ERR_UNSUPPORTED;
        return -1;
    }
    if (result != 0) {
        packet->error = result;
        return -1;
    }
    return 0;
}

static int submit_h264(VaSession *session, const uint8_t *data, size_t length,
                       NativeVideoTime_t time, NativeVideoOutput_t *out)
{
    H264PacketContext packet = { .session = session };
    if (iterate_nals(data, length, session->nal_length_size,
                     h264_packet_nal, &packet) != 0 || packet.num_slices == 0) {
        return packet.error ? map_status(packet.error) : VA_SHIM_BAD_DATA;
    }
    for (int i = 1; i < packet.num_slices; ++i) {
        if (packet.slices[i].pps_id != packet.slices[0].pps_id
            || packet.slices[i].frame_num != packet.slices[0].frame_num
            || packet.slices[i].nal_unit_type != packet.slices[0].nal_unit_type
            || packet.slices[i].slice_type != packet.slices[0].slice_type)
            return VA_SHIM_UNSUPPORTED;
    }
    H264Slice *slice = &packet.slices[0];
    int result = h264_begin_picture(session->h264, slice);
    if (result != H264_OK) {
        return map_status(result);
    }

    VaSurface *surface = allocate_surface(session);
    if (!surface)
        return VA_SHIM_BUSY;

    VAPictureParameterBufferH264 picture;
    result = h264_build_picture(session->h264, slice, surface->id, &picture);
    if (result != H264_OK) {
        surface->in_use = 0;
        return map_status(result);
    }
    VAIQMatrixBufferH264 iq;
    h264_build_iq_matrix(&iq);

    session->num_buffers = 0;
    if (add_buffer(session, VAPictureParameterBufferType, sizeof(picture), 1, &picture) != 0
        || add_buffer(session, VAIQMatrixBufferType, sizeof(iq), 1, &iq) != 0) {
        destroy_buffers(session);
        surface->in_use = 0;
        return VA_SHIM_ALLOC;
    }
    for (int i = 0; i < packet.num_slices; ++i) {
        VASliceParameterBufferH264 slice_param;
        result = h264_build_slice(session->h264, &packet.slices[i], &slice_param);
        if (result != H264_OK) {
            destroy_buffers(session);
            surface->in_use = 0;
            return map_status(result);
        }
        const uint8_t *nal = packet.slices[i].nal_ptr;
        const size_t nal_length = (size_t)packet.slices[i].nal_size;
        if (!nal || nal_length == 0) {
            destroy_buffers(session);
            surface->in_use = 0;
            return VA_SHIM_BAD_DATA;
        }
        if (add_buffer(session, VASliceParameterBufferType, sizeof(slice_param), 1,
                       &slice_param) != 0
            || add_buffer(session, VASliceDataBufferType, (unsigned)nal_length, 1,
                          (void *)nal) != 0) {
            destroy_buffers(session);
            surface->in_use = 0;
            return VA_SHIM_ALLOC;
        }
    }

    VAStatus status = vaBeginPicture(session->display, session->context, surface->id);
    if (status != VA_STATUS_SUCCESS) {
        destroy_buffers(session);
        surface->in_use = 0;
        return VA_SHIM_DEVICE;
    }
    status = vaRenderPicture(session->display, session->context, session->buffers,
                             session->num_buffers);
    if (status == VA_STATUS_SUCCESS)
        status = vaEndPicture(session->display, session->context);
    if (status == VA_STATUS_SUCCESS)
        status = vaSyncSurface(session->display, surface->id);
    destroy_buffers(session);
    if (status != VA_STATUS_SUCCESS) {
        surface->in_use = 0;
        session->failed = 1;
        return VA_SHIM_DEVICE;
    }

    result = h264_end_picture(session->h264, slice, surface->id);
    if (result != H264_OK) {
        surface->in_use = 0;
        session->failed = 1;
        return map_status(result);
    }
    update_dpb_flags(session);
    surface->in_use = 0;
    surface->lease = 1;
    out->status = VA_SHIM_OK;
    out->surface = handle_from_surface(surface);
    out->time = time;
    out->allocated = (size_t)session->surface_bytes;
    return VA_SHIM_OK;
}

/* HEVC submit. */
typedef struct {
    VaSession *session;
    HevcSlice slice;
    int have_slice;
    int error;
} HevcPacketContext;

static int hevc_packet_nal(const uint8_t *nal, size_t length, void *context)
{
    HevcPacketContext *packet = context;
    if (length < 2) {
        packet->error = HEVC_ERR_DATA;
        return -1;
    }
    const int type = (nal[0] >> 1) & 0x3f;
    int result;
    switch (type) {
    case 32: /* VPS */
        result = hevc_parse_vps(packet->session->hevc, nal, length);
        break;
    case 33:
        result = hevc_parse_sps(packet->session->hevc, nal, length);
        break;
    case 34:
        result = hevc_parse_pps(packet->session->hevc, nal, length);
        break;
    case 35: /* access unit delimiter */
    case 36: /* end of sequence */
    case 37: /* end of bitstream */
    case 38: /* filler data */
    case 39: /* SEI prefix */
    case 40: /* SEI suffix */
        return 0;
    default:
        if (type <= 31) {
            if (packet->have_slice) {
                packet->error = HEVC_ERR_UNSUPPORTED;
                return -1;
            }
            result = hevc_parse_slice(packet->session->hevc, nal, length,
                                      &packet->slice);
            if (result == 0)
                packet->have_slice = 1;
        } else {
            packet->error = HEVC_ERR_UNSUPPORTED;
            return -1;
        }
        break;
    }
    if (result != 0) {
        packet->error = result;
        return -1;
    }
    return 0;
}

static int submit_hevc(VaSession *session, const uint8_t *data, size_t length,
                       NativeVideoTime_t time, NativeVideoOutput_t *out)
{
    HevcPacketContext packet = { .session = session };
    if (iterate_nals(data, length, session->nal_length_size,
                     hevc_packet_nal, &packet) != 0 || !packet.have_slice) {
        return packet.error ? map_status(packet.error) : VA_SHIM_BAD_DATA;
    }
    HevcSlice *slice = &packet.slice;
    int result = hevc_begin_picture(session->hevc, slice);
    if (result != HEVC_OK) {
        return map_status(result);
    }
    VaSurface *surface = allocate_surface(session);
    if (!surface)
        return VA_SHIM_BUSY;
    VAPictureParameterBufferHEVC picture;
    result = hevc_build_picture(session->hevc, slice, surface->id, &picture);
    if (result != HEVC_OK) {
        surface->in_use = 0;
        return map_status(result);
    }
    VASliceParameterBufferHEVC slice_param;
    result = hevc_build_slice(session->hevc, slice, &slice_param);
    if (result != HEVC_OK) {
        surface->in_use = 0;
        return map_status(result);
    }
    session->num_buffers = 0;
    if (add_buffer(session, VAPictureParameterBufferType, sizeof(picture), 1, &picture) != 0
        || add_buffer(session, VASliceParameterBufferType, sizeof(slice_param), 1,
                      &slice_param) != 0
        || add_buffer(session, VASliceDataBufferType, (unsigned)slice->nal_size, 1,
                      (void *)slice->nal_ptr) != 0) {
        destroy_buffers(session);
        surface->in_use = 0;
        return VA_SHIM_ALLOC;
    }
    VAStatus status = vaBeginPicture(session->display, session->context, surface->id);
    if (status != VA_STATUS_SUCCESS) {
        destroy_buffers(session);
        surface->in_use = 0;
        return VA_SHIM_DEVICE;
    }
    status = vaRenderPicture(session->display, session->context, session->buffers,
                             session->num_buffers);
    if (status == VA_STATUS_SUCCESS)
        status = vaEndPicture(session->display, session->context);
    if (status == VA_STATUS_SUCCESS)
        status = vaSyncSurface(session->display, surface->id);
    destroy_buffers(session);
    if (status != VA_STATUS_SUCCESS) {
        surface->in_use = 0;
        session->failed = 1;
        return VA_SHIM_DEVICE;
    }
    result = hevc_end_picture(session->hevc, slice, surface->id);
    if (result != HEVC_OK) {
        surface->in_use = 0;
        session->failed = 1;
        return map_status(result);
    }
    update_dpb_flags(session);
    surface->in_use = 0;
    surface->lease = 1;
    out->status = VA_SHIM_OK;
    out->surface = handle_from_surface(surface);
    out->time = time;
    out->allocated = (size_t)session->surface_bytes;
    return VA_SHIM_OK;
}

static NativeVideoOpened_t open_locked(NativeVideoConfig_t config, VideoParameterSets_t sets)
{
    NativeVideoOpened_t opened = { .status = VA_SHIM_BAD_DATA };
    if (!sets.ptr || sets.len == 0)
        return opened;
    if (config.codec != 1 && config.codec != 2)
        return opened;
    if (config.chroma_depth != 8)
        return (NativeVideoOpened_t){ .status = VA_SHIM_UNSUPPORTED };
    if (config.full_range > 1)
        return opened;
    if (config.nal_length_size != 1 && config.nal_length_size != 2
        && config.nal_length_size != 4)
        return opened;

    VaSession *session = calloc(1, sizeof(*session));
    if (!session)
        return (NativeVideoOpened_t){ .status = VA_SHIM_ALLOC };
    session->config = VA_INVALID_ID;
    session->context = VA_INVALID_ID;
    session->codec = config.codec;
    session->chroma_depth = config.chroma_depth;
    session->full_range = config.full_range;
    session->nal_length_size = config.nal_length_size;

    int profile_idc = 0;
    int hevc_dpb_minus1 = 0;
    int admitted_pps_id = -1;
    if (config.codec == 1) {
        session->h264 = h264_new();
        if (!session->h264) {
            destroy_session(session);
            return (NativeVideoOpened_t){ .status = VA_SHIM_ALLOC };
        }
        for (size_t i = 0; i < sets.len; ++i) {
            const uint8_t *nal = sets.ptr[i].ptr;
            const size_t length = sets.ptr[i].len;
            if (!nal || length == 0)
                continue;
            const int type = nal[0] & 0x1f;
            int result = 0;
            if (type == 7)
                result = h264_parse_sps(session->h264, nal, length);
            else if (type == 8)
                result = h264_parse_pps(session->h264, nal, length);
            if (result != H264_OK) {
                destroy_session(session);
                return (NativeVideoOpened_t){ .status = map_status(result) };
            }
        }
        int pps_id = -1;
        for (int i = 0; i < H264_MAX_PPS; ++i) {
            if (session->h264->pps[i].valid) {
                pps_id = i;
                break;
            }
        }
        if (pps_id < 0) {
            destroy_session(session);
            return (NativeVideoOpened_t){ .status = VA_SHIM_BAD_DATA };
        }
        admitted_pps_id = pps_id;
        int coded_w, coded_h, visible_w, visible_h;
        const int result = h264_visible_size(session->h264, pps_id, &coded_w,
                                             &coded_h, &visible_w, &visible_h);
        if (result != H264_OK) {
            destroy_session(session);
            return (NativeVideoOpened_t){ .status = map_status(result) };
        }
        if (coded_w <= 0 || coded_h <= 0 || visible_w <= 0 || visible_h <= 0
            || visible_w > coded_w || visible_h > coded_h) {
            destroy_session(session);
            return (NativeVideoOpened_t){ .status = VA_SHIM_BAD_DATA };
        }
        session->coded_width = coded_w;
        session->coded_height = coded_h;
        profile_idc = session->h264->sps[session->h264->pps[pps_id].sps_id].profile_idc;
    } else {
        session->hevc = hevc_new();
        if (!session->hevc) {
            destroy_session(session);
            return (NativeVideoOpened_t){ .status = VA_SHIM_ALLOC };
        }
        for (size_t i = 0; i < sets.len; ++i) {
            const uint8_t *nal = sets.ptr[i].ptr;
            const size_t length = sets.ptr[i].len;
            if (!nal || length < 2)
                continue;
            const int type = (nal[0] >> 1) & 0x3f;
            int result = 0;
            if (type == 32)
                result = hevc_parse_vps(session->hevc, nal, length);
            else if (type == 33)
                result = hevc_parse_sps(session->hevc, nal, length);
            else if (type == 34)
                result = hevc_parse_pps(session->hevc, nal, length);
            if (result != HEVC_OK) {
                destroy_session(session);
                return (NativeVideoOpened_t){ .status = map_status(result) };
            }
        }
        int pps_id = -1;
        for (int i = 0; i < HEVC_MAX_PPS; ++i) {
            if (session->hevc->pps[i].valid) {
                pps_id = i;
                break;
            }
        }
        if (pps_id < 0) {
            destroy_session(session);
            return (NativeVideoOpened_t){ .status = VA_SHIM_BAD_DATA };
        }
        admitted_pps_id = pps_id;
        int coded_w, coded_h, visible_w, visible_h;
        const int result = hevc_visible_size(session->hevc, pps_id, &coded_w,
                                             &coded_h, &visible_w, &visible_h);
        if (result != HEVC_OK) {
            destroy_session(session);
            return (NativeVideoOpened_t){ .status = map_status(result) };
        }
        if (coded_w <= 0 || coded_h <= 0 || visible_w <= 0 || visible_h <= 0
            || visible_w > coded_w || visible_h > coded_h) {
            destroy_session(session);
            return (NativeVideoOpened_t){ .status = VA_SHIM_BAD_DATA };
        }
        session->coded_width = coded_w;
        session->coded_height = coded_h;
        const HevcSps *sps = &session->hevc->sps[session->hevc->pps[pps_id].sps_id];
        profile_idc = sps->profile_idc;
        hevc_dpb_minus1 = sps->max_dec_pic_buffering_minus1;
    }

    VAProfile profile;
    if (config.codec == 1) {
        profile = VAProfileH264Main;
        if (profile_idc == 100 || profile_idc == 110 || profile_idc == 122
            || profile_idc == 244)
            profile = VAProfileH264High;
        else if (profile_idc == 66)
            profile = VAProfileH264ConstrainedBaseline;
    } else {
        profile = profile_idc == 2 ? VAProfileHEVCMain10 : VAProfileHEVCMain;
    }

    const int display_result = open_display_for_profile(profile);
    if (display_result != 0) {
        destroy_session(session);
        return (NativeVideoOpened_t){
            .status = display_result == 2 ? VA_SHIM_UNSUPPORTED : VA_SHIM_DEVICE
        };
    }
    session->display = g_display;
    session->display_ref = 1;

    VAStatus status = vaCreateConfig(session->display, profile, VAEntrypointVLD,
                                     NULL, 0, &session->config);
    if (status != VA_STATUS_SUCCESS) {
        destroy_session(session);
        return (NativeVideoOpened_t){ .status = VA_SHIM_UNSUPPORTED };
    }

    int max_refs = 1;
    if (session->h264) {
        /* The admitted PPS is the one the dimensions came from, never the
         * first valid PPS in the array. */
        if (admitted_pps_id >= 0 && admitted_pps_id < H264_MAX_PPS
            && session->h264->pps[admitted_pps_id].valid) {
            const int sps_id = session->h264->pps[admitted_pps_id].sps_id;
            if (sps_id >= 0 && sps_id < H264_MAX_SPS)
                max_refs = session->h264->sps[sps_id].max_num_ref_frames;
        }
    } else if (session->hevc) {
        max_refs = hevc_dpb_minus1 + 1;
    }
    int pool = (max_refs > 0 ? max_refs : 1) + VA_DEFAULT_POOL_EXTRA;
    if (pool > 64)
        pool = 64;
    session->pool_size = pool;
    session->surfaces = calloc((size_t)pool, sizeof(*session->surfaces));
    session->surface_ids = calloc((size_t)pool, sizeof(*session->surface_ids));
    if (!session->surfaces || !session->surface_ids) {
        destroy_session(session);
        return (NativeVideoOpened_t){ .status = VA_SHIM_ALLOC };
    }

    VASurfaceAttrib attrib;
    memset(&attrib, 0, sizeof(attrib));
    attrib.type = VASurfaceAttribPixelFormat;
    attrib.flags = VA_SURFACE_ATTRIB_SETTABLE;
    attrib.value.type = VAGenericValueTypeInteger;
    attrib.value.value.i = VA_FOURCC_NV12;
    status = vaCreateSurfaces(session->display, VA_RT_FORMAT_YUV420,
                              (unsigned)session->coded_width,
                              (unsigned)session->coded_height,
                              session->surface_ids, (unsigned)pool, &attrib, 1);
    if (status != VA_STATUS_SUCCESS) {
        destroy_session(session);
        return (NativeVideoOpened_t){ .status = VA_SHIM_DEVICE };
    }
    session->surfaces_created = 1;

    for (int i = 0; i < pool; ++i) {
        VaSurface *surface = &session->surfaces[i];
        surface->id = session->surface_ids[i];
        surface->session = session;
        surface->index = i;
        surface->generation = ++g_generation;
        if (surface->generation == 0)
            surface->generation = ++g_generation;
        surface->width = session->coded_width;
        surface->height = session->coded_height;
        /* Allocate a process-wide handle slot. VA surface ids are not unique
         * across displays and are not a stable caller handle. */
        int slot = -1;
        for (int k = 0; k < VA_MAX_SURFACE_ID; ++k) {
            if (!g_surfaces[k]) {
                slot = k;
                break;
            }
        }
        if (slot < 0) {
            destroy_session(session);
            return (NativeVideoOpened_t){ .status = VA_SHIM_ALLOC };
        }
        surface->slot = slot;
        surface->slot_valid = 1;
        g_surfaces[slot] = surface;
    }

    status = vaCreateContext(session->display, session->config,
                             session->coded_width, session->coded_height,
                             VA_PROGRESSIVE, session->surface_ids, pool,
                             &session->context);
    if (status != VA_STATUS_SUCCESS) {
        destroy_session(session);
        return (NativeVideoOpened_t){ .status = VA_SHIM_DEVICE };
    }

    /* One linear NV12 image is reused for every readback. vaGetImage writes
     * the coded picture into it, and copy_crop reads the validated visible
     * rectangle. The direct nvidia backend exports tiled DRM objects, so the
     * derived-image path is not available there. */
    VAImageFormat format;
    memset(&format, 0, sizeof(format));
    format.fourcc = VA_FOURCC_NV12;
    format.byte_order = VA_LSB_FIRST;
    format.bits_per_pixel = 12;
    status = vaCreateImage(session->display, &format,
                           session->coded_width, session->coded_height,
                           &session->readback);
    if (status == VA_STATUS_SUCCESS)
        session->readback_valid = 1;

    /* One surface's allocation, including the driver's pitch alignment. */
    int surface_bytes = session->coded_width * session->coded_height * 3 / 2;
    VAImage probe;
    if (vaDeriveImage(session->display, session->surface_ids[0], &probe)
        == VA_STATUS_SUCCESS) {
        const int probe_bound = probe.pitches[0] * session->coded_height
            + probe.pitches[1] * ((session->coded_height + 1) / 2);
        if (probe_bound > surface_bytes)
            surface_bytes = probe_bound;
        vaDestroyImage(session->display, probe.image_id);
    }
    surface_bytes = (surface_bytes + 4095) & ~4095;

    /* The readback image is allocated once and is not part of the surface
     * pool. Account it once, beside every pool surface. */
    int readback_bytes = 0;
    if (session->readback_valid)
        readback_bytes = ((int)session->readback.data_size + 4095) & ~4095;

    const size_t total = (size_t)pool * (size_t)surface_bytes
        + (size_t)readback_bytes;
    if (total > (size_t)INT_MAX) {
        destroy_session(session);
        return (NativeVideoOpened_t){ .status = VA_SHIM_ALLOC };
    }
    session->surface_bytes = surface_bytes;
    session->surface_bound = (int)total;

    /* Allocate a process-wide session slot and generation. The caller's
     * handle is opaque and remains valid only until close. */
    int slot = -1;
    for (int k = 0; k < VA_MAX_SESSIONS; ++k) {
        if (!g_sessions[k].session) {
            slot = k;
            break;
        }
    }
    if (slot < 0) {
        destroy_session(session);
        return (NativeVideoOpened_t){ .status = VA_SHIM_ALLOC };
    }
    session->slot = slot;
    session->generation = ++g_session_generation;
    if (session->generation == 0)
        session->generation = ++g_session_generation;
    session->registered = 1;
    g_sessions[slot].session = session;
    g_sessions[slot].generation = session->generation;

    opened.status = VA_SHIM_OK;
    opened.session = handle_from_session(session);
    opened.surface_bound = total;
    return opened;
}

NativeVideoOpened_t ocelli_va_open(NativeVideoConfig_t config, VideoParameterSets_t sets)
{
    pthread_mutex_lock(&g_lock);
    const NativeVideoOpened_t opened = open_locked(config, sets);
    pthread_mutex_unlock(&g_lock);
    return opened;
}

static NativeVideoOutput_t submit_locked(size_t handle, VideoBytes_t bytes, NativeVideoTime_t time)
{
    NativeVideoOutput_t out = { .status = VA_SHIM_BAD_DATA };
    VaSession *session = session_from_handle(handle);
    if (!session)
        return (NativeVideoOutput_t){ .status = VA_SHIM_STALE };
    if (session->failed || !bytes.ptr || bytes.len == 0 || time.scale <= 0)
        return out;
    int result = VA_SHIM_BAD_DATA;
    if (session->codec == 1)
        result = submit_h264(session, bytes.ptr, bytes.len, time, &out);
    else if (session->codec == 2)
        result = submit_hevc(session, bytes.ptr, bytes.len, time, &out);
    if (result != VA_SHIM_OK)
        out.status = result;
    return out;
}

NativeVideoOutput_t ocelli_va_submit(size_t handle, VideoBytes_t bytes, NativeVideoTime_t time)
{
    pthread_mutex_lock(&g_lock);
    const NativeVideoOutput_t out = submit_locked(handle, bytes, time);
    pthread_mutex_unlock(&g_lock);
    return out;
}

/* Validate one plane range against the mapped image's declared size. The
 * crop has already been checked against the coded dimensions and the output
 * length, so this rejects a driver-reported pitch, offset or data size that
 * would read outside the mapped buffer. */
static int image_range_fits(const VAImage *image, unsigned plane,
                            size_t start, size_t rows, size_t span)
{
    if (plane >= image->num_planes)
        return 0;
    if (rows == 0 || span == 0 || image->pitches[plane] < span)
        return 0;
    const size_t last = start + (rows - 1) * (size_t)image->pitches[plane] + span;
    return last <= image->data_size;
}

static int copy_from_image(VaSession *session, VASurfaceID id,
                           const NativeVideoCrop_t *crop, const OutputBytes_t *output,
                           size_t cw, size_t ch, size_t y_bytes)
{
    VAImage image;
    VAStatus status = vaDeriveImage(session->display, id, &image);
    if (status != VA_STATUS_SUCCESS) {
        return 0;
    }
    if (image.format.fourcc != VA_FOURCC_NV12
        || image.width < (unsigned)(crop->left + crop->width)
        || image.height < (unsigned)(crop->top + crop->height)
        || image.num_planes < 2) {
        vaDestroyImage(session->display, image.image_id);
        return 0;
    }
    const size_t y_span = crop->left + crop->width;
    const size_t uv_span = (crop->left / 2) * 2 + cw * 2;
    if (!image_range_fits(&image, 0,
                          image.offsets[0] + (size_t)crop->top * image.pitches[0],
                          crop->height, y_span)
        || !image_range_fits(&image, 1,
                             image.offsets[1] + (size_t)(crop->top / 2) * image.pitches[1],
                             ch, uv_span)) {
        vaDestroyImage(session->display, image.image_id);
        return 0;
    }
    void *mapped = NULL;
    status = vaMapBuffer(session->display, image.buf, &mapped);
    if (status != VA_STATUS_SUCCESS) {
        vaDestroyImage(session->display, image.image_id);
        return 0;
    }
    const uint8_t *base = mapped;
    const uint8_t *y = base + image.offsets[0];
    const uint8_t *uv = base + image.offsets[1];
    for (size_t row = 0; row < crop->height; ++row) {
        memcpy(output->ptr + row * crop->width,
               y + (crop->top + row) * image.pitches[0] + crop->left,
               crop->width);
    }
    for (size_t row = 0; row < ch; ++row) {
        memcpy(output->ptr + y_bytes + row * cw * 2,
               uv + (crop->top / 2 + row) * image.pitches[1] + (crop->left / 2) * 2,
               cw * 2);
    }
    vaUnmapBuffer(session->display, image.buf);
    vaDestroyImage(session->display, image.image_id);
    return 1;
}

/* vaGetImage copies a surface into the session's linear NV12 readback image.
 * The direct nvidia backend exports tiled DRM objects, so this is the
 * portable readback path. The image is created once at admission, so a frame
 * copy allocates no image or buffer. */
static int copy_from_get_image(VaSession *session, VASurfaceID id,
                               const NativeVideoCrop_t *crop, const OutputBytes_t *output,
                               size_t cw, size_t ch, size_t y_bytes)
{
    if (!session->readback_valid)
        return 0;
    VAImage *image = &session->readback;
    VAStatus status = vaGetImage(session->display, id, 0, 0,
                                 (unsigned)session->coded_width,
                                 (unsigned)session->coded_height, image->image_id);
    if (status != VA_STATUS_SUCCESS)
        return 0;
    if (image->format.fourcc != VA_FOURCC_NV12
        || image->width < (unsigned)(crop->left + crop->width)
        || image->height < (unsigned)(crop->top + crop->height)
        || image->num_planes < 2)
        return 0;
    const size_t y_span = crop->left + crop->width;
    const size_t uv_span = (crop->left / 2) * 2 + cw * 2;
    if (!image_range_fits(image, 0,
                          image->offsets[0] + (size_t)crop->top * image->pitches[0],
                          crop->height, y_span)
        || !image_range_fits(image, 1,
                             image->offsets[1] + (size_t)(crop->top / 2) * image->pitches[1],
                             ch, uv_span))
        return 0;
    void *mapped = NULL;
    status = vaMapBuffer(session->display, image->buf, &mapped);
    if (status != VA_STATUS_SUCCESS)
        return 0;
    const uint8_t *base = mapped;
    const uint8_t *y = base + image->offsets[0];
    const uint8_t *uv = base + image->offsets[1];
    for (size_t row = 0; row < crop->height; ++row) {
        memcpy(output->ptr + row * crop->width,
               y + (crop->top + row) * image->pitches[0] + crop->left,
               crop->width);
    }
    for (size_t row = 0; row < ch; ++row) {
        memcpy(output->ptr + y_bytes + row * cw * 2,
               uv + (crop->top / 2 + row) * image->pitches[1] + (crop->left / 2) * 2,
               cw * 2);
    }
    vaUnmapBuffer(session->display, image->buf);
    return 1;
}

/* Validate one exported PRIME layer against its DRM object size. The crop
 * has already been checked against the coded dimensions and the output
 * length, so this rejects a driver-reported pitch, offset or object size
 * that would read outside the mapping. */
static int prime_layer_fits(const VADRMPRIMESurfaceDescriptor *desc,
                            uint32_t object_index, uint32_t offset,
                            uint32_t pitch, size_t rows, size_t span)
{
    if (object_index >= desc->num_objects || rows == 0 || span == 0)
        return 0;
    if (pitch < span)
        return 0;
    const size_t last = (size_t)offset + (rows - 1) * (size_t)pitch + span;
    return last <= desc->objects[object_index].size;
}

/* The direct nvidia backend exports surfaces as DRM PRIME 2 objects. The
 * derived-image path is tried first because it is cheaper where supported. */
static int copy_from_prime(VaSession *session, VASurfaceID id,
                           const NativeVideoCrop_t *crop, const OutputBytes_t *output,
                           size_t cw, size_t ch, size_t y_bytes)
{
    VADRMPRIMESurfaceDescriptor desc;
    memset(&desc, 0, sizeof(desc));
    VAStatus status = vaExportSurfaceHandle(session->display, id,
        VA_SURFACE_ATTRIB_MEM_TYPE_DRM_PRIME_2,
        VA_EXPORT_SURFACE_READ_ONLY | VA_EXPORT_SURFACE_SEPARATE_LAYERS, &desc);
    if (status != VA_STATUS_SUCCESS) {
        return 0;
    }
    int linear = 1;
    for (uint32_t i = 0; i < desc.num_objects; ++i)
        if (desc.objects[i].drm_format_modifier != 0)
            linear = 0;
    if (desc.fourcc != VA_FOURCC_NV12 || desc.num_layers < 2
        || desc.num_objects == 0 || desc.num_objects > 4 || !linear
        || desc.layers[0].num_planes < 1 || desc.layers[1].num_planes < 1) {
        for (uint32_t i = 0; i < desc.num_objects; ++i)
            close(desc.objects[i].fd);
        return 0;
    }
    void *maps[4] = { NULL, NULL, NULL, NULL };
    int ok = 1;
    for (uint32_t i = 0; i < desc.num_objects; ++i) {
        maps[i] = mmap(NULL, desc.objects[i].size, PROT_READ, MAP_SHARED,
                       desc.objects[i].fd, 0);
        close(desc.objects[i].fd);
        if (maps[i] == MAP_FAILED) {
            maps[i] = NULL;
            ok = 0;
        }
    }
    if (ok) {
        const uint32_t y_obj = desc.layers[0].object_index[0];
        const uint32_t y_off = desc.layers[0].offset[0];
        const uint32_t y_pitch = desc.layers[0].pitch[0];
        const uint32_t uv_obj = desc.layers[1].object_index[0];
        const uint32_t uv_off = desc.layers[1].offset[0];
        const uint32_t uv_pitch = desc.layers[1].pitch[0];
        const size_t y_span = crop->left + crop->width;
        const size_t uv_span = (crop->left / 2) * 2 + cw * 2;
        if (!prime_layer_fits(&desc, y_obj, y_off, y_pitch, crop->height, y_span)
            || !prime_layer_fits(&desc, uv_obj, uv_off, uv_pitch, ch, uv_span)) {
            ok = 0;
        } else {
            const uint8_t *y = (const uint8_t *)maps[y_obj] + y_off;
            const uint8_t *uv = (const uint8_t *)maps[uv_obj] + uv_off;
            for (size_t row = 0; row < crop->height; ++row) {
                memcpy(output->ptr + row * crop->width,
                       y + (crop->top + row) * y_pitch + crop->left,
                       crop->width);
            }
            for (size_t row = 0; row < ch; ++row) {
                memcpy(output->ptr + y_bytes + row * cw * 2,
                       uv + (crop->top / 2 + row) * uv_pitch + (crop->left / 2) * 2,
                       cw * 2);
            }
        }
    }
    for (uint32_t i = 0; i < desc.num_objects; ++i)
        if (maps[i])
            munmap(maps[i], desc.objects[i].size);
    return ok;
}

static uint8_t copy_crop_locked(size_t handle, NativeVideoConfig_t config,
                                NativeVideoCrop_t crop, OutputBytes_t output)
{
    VaSurface *surface = surface_from_handle(handle);
    if (!surface || surface->destroyed || surface->lease == 0
        || !output.ptr || output.len == 0) {
        return 0;
    }
    VaSession *session = surface->session;
    if (config.chroma_depth != 8 || config.full_range > 1)
        return 0;
    if (crop.width == 0 || crop.height == 0 || (crop.left & 1) || (crop.top & 1))
        return 0;
    if (crop.left > crop.coded_width || crop.width > crop.coded_width - crop.left
        || crop.top > crop.coded_height || crop.height > crop.coded_height - crop.top)
        return 0;
    if (crop.left + crop.width > (size_t)surface->width
        || crop.top + crop.height > (size_t)surface->height)
        return 0;
    const size_t cw = crop.width / 2 + crop.width % 2;
    const size_t ch = crop.height / 2 + crop.height % 2;
    const size_t y_bytes = crop.width * crop.height;
    const size_t chroma_bytes = cw * ch;
    if (output.len != y_bytes + 2 * chroma_bytes)
        return 0;

    if (copy_from_image(session, surface->id, &crop, &output, cw, ch, y_bytes))
        return 1;
    if (copy_from_get_image(session, surface->id, &crop, &output, cw, ch, y_bytes))
        return 1;
    return (uint8_t)copy_from_prime(session, surface->id, &crop, &output, cw, ch, y_bytes);
}

uint8_t ocelli_va_copy_crop(size_t handle, NativeVideoConfig_t config,
                            NativeVideoCrop_t crop, OutputBytes_t output)
{
    pthread_mutex_lock(&g_lock);
    const uint8_t result = copy_crop_locked(handle, config, crop, output);
    pthread_mutex_unlock(&g_lock);
    return result;
}

void ocelli_va_release_surface(size_t handle)
{
    pthread_mutex_lock(&g_lock);
    VaSurface *surface = surface_from_handle(handle);
    if (surface) {
        if (surface->lease > 0)
            --surface->lease;
        if (surface->lease == 0 && !surface->dpb_ref)
            surface->in_use = 0;
    }
    pthread_mutex_unlock(&g_lock);
}

void ocelli_va_close(size_t handle)
{
    pthread_mutex_lock(&g_lock);
    VaSession *session = session_from_handle(handle);
    if (session) {
        for (int i = 0; i < session->pool_size; ++i)
            session->surfaces[i].destroyed = 1;
        /* destroy_session clears the registry entry, so a duplicate close
         * with the same handle is a no-op rather than a second free. */
        destroy_session(session);
    }
    pthread_mutex_unlock(&g_lock);
}
