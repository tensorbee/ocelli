/* Linux VA-API VLD backend for the folder viewer's private native video ABI.
 *
 * The exported functions match platform/native_video_abi.h. The backend owns
 * the VA display, config, context and surfaces. The caller receives an opaque
 * handle and never sees a VA object.
 */
#ifndef OCELLI_VA_DECODE_H
#define OCELLI_VA_DECODE_H

#include "native_video_abi.h"

/* Negative status values at the private boundary. The Rust adapter maps these
 * to its named refusals. Zero is success. */
enum {
    VA_SHIM_OK = 0,
    VA_SHIM_UNSUPPORTED = -1,
    VA_SHIM_BAD_DATA = -2,
    VA_SHIM_BUSY = -3,
    VA_SHIM_ALLOC = -4,
    VA_SHIM_DEVICE = -5,
    VA_SHIM_STALE = -6,
};

NativeVideoOpened_t ocelli_va_open(NativeVideoConfig_t config, VideoParameterSets_t sets);
NativeVideoOutput_t ocelli_va_submit(size_t session, VideoBytes_t bytes, NativeVideoTime_t time);
uint8_t ocelli_va_copy_crop(size_t surface, NativeVideoConfig_t config,
                            NativeVideoCrop_t crop, OutputBytes_t output);
void ocelli_va_release_surface(size_t surface);
void ocelli_va_close(size_t session);

#endif /* OCELLI_VA_DECODE_H */
