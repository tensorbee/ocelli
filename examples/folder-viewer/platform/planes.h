#ifndef OCELLI_VT_PLANES_H
#define OCELLI_VT_PLANES_H
#include <CoreVideo/CoreVideo.h>
#include <stdbool.h>
#include <stdint.h>

/// Returns the actual retained allocation. Zero means it cannot be charged.
size_t ocelli_vt_storage(CVPixelBufferRef pixel);

/// Copy the authorised visible crop to tight NV12 or planar little-endian I420P10.
bool ocelli_vt_copy(CVPixelBufferRef pixel, uint8_t depth, bool full_range,
                    size_t left, size_t top, size_t width, size_t height,
                    uint8_t *destination, size_t length);

#endif
