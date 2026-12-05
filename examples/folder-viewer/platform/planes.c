#include "planes.h"
#include <IOSurface/IOSurface.h>
#include <string.h>

size_t ocelli_vt_storage(CVPixelBufferRef pixel) {
    if (pixel == NULL) return 0;
    IOSurfaceRef surface = CVPixelBufferGetIOSurface(pixel);
    return surface ? IOSurfaceGetAllocSize(surface) : CVPixelBufferGetDataSize(pixel);
}

static bool multiply(size_t a, size_t b, size_t *product) {
    if (b != 0 && a > SIZE_MAX / b) return false;
    *product = a * b;
    return true;
}

static bool contains_plane(CVPixelBufferRef pixel, size_t plane,
                           size_t x, size_t y, size_t width, size_t height,
                           size_t component_bytes) {
    size_t plane_width = CVPixelBufferGetWidthOfPlane(pixel, plane);
    size_t plane_height = CVPixelBufferGetHeightOfPlane(pixel, plane);
    size_t stride = CVPixelBufferGetBytesPerRowOfPlane(pixel, plane);
    size_t row_end;
    size_t plane_bytes;
    return x <= plane_width && width <= plane_width - x
        && y <= plane_height && height <= plane_height - y
        && multiply(x + width, component_bytes, &row_end) && row_end <= stride
        && multiply(plane_height, stride, &plane_bytes);
}

/// CoreVideo P010 packs ten significant bits above six low-order bits.
static void unpack_p010(const uint8_t *source, uint8_t *target) {
    uint32_t value = ((uint32_t)source[1] << 8) | source[0];
    value >>= 6;
    target[0] = (uint8_t)value;
    target[1] = (uint8_t)(value >> 8);
}

bool ocelli_vt_copy(CVPixelBufferRef pixel, uint8_t depth, bool full_range,
                    size_t left, size_t top, size_t width, size_t height,
                    uint8_t *destination, size_t length) {
    if (!pixel || !destination || width == 0 || height == 0
        || (left & 1) || (top & 1) || CVPixelBufferGetPlaneCount(pixel) != 2) return false;
    OSType format;
    size_t word;
    switch (depth) {
    case 8:
        format = full_range ? kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
                            : kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange;
        word = 1;
        break;
    case 10:
        format = full_range ? kCVPixelFormatType_420YpCbCr10BiPlanarFullRange
                            : kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange;
        word = 2;
        break;
    default:
        return false;
    }
    if (CVPixelBufferGetPixelFormatType(pixel) != format) return false;
    const size_t cw = width / 2 + width % 2;
    const size_t ch = height / 2 + height % 2;
    size_t y_bytes;
    size_t chroma_bytes;
    if (!multiply(width, height, &y_bytes) || !multiply(y_bytes, word, &y_bytes)
        || !multiply(cw, ch, &chroma_bytes) || !multiply(chroma_bytes, word, &chroma_bytes)
        || y_bytes > length || chroma_bytes > (length - y_bytes) / 2
        || y_bytes + 2 * chroma_bytes != length
        || !contains_plane(pixel, 0, left, top, width, height, word)
        || !contains_plane(pixel, 1, left / 2, top / 2, cw, ch, 2 * word)) return false;
    if (CVPixelBufferLockBaseAddress(pixel, kCVPixelBufferLock_ReadOnly) != kCVReturnSuccess) return false;
    const uint8_t *y = CVPixelBufferGetBaseAddressOfPlane(pixel, 0);
    const uint8_t *uv = CVPixelBufferGetBaseAddressOfPlane(pixel, 1);
    if (y && uv) {
        const size_t y_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel, 0);
        const size_t uv_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel, 1);
        for (size_t row = 0; row < height; ++row) {
            const uint8_t *input = y + (top + row) * y_stride + left * word;
            uint8_t *output = destination + row * width * word;
            if (word == 1) memcpy(output, input, width);
            else for (size_t col = 0; col < width; ++col) unpack_p010(input + 2 * col, output + 2 * col);
        }
        for (size_t row = 0; row < ch; ++row) {
            const uint8_t *input = uv + (top / 2 + row) * uv_stride + (left / 2) * 2 * word;
            if (word == 1) {
                memcpy(destination + y_bytes + row * cw * 2, input, cw * 2);
            } else {
                uint8_t *cb = destination + y_bytes + row * cw * 2;
                uint8_t *cr = cb + chroma_bytes;
                for (size_t col = 0; col < cw; ++col) {
                    unpack_p010(input + 4 * col, cb + 2 * col);
                    unpack_p010(input + 4 * col + 2, cr + 2 * col);
                }
            }
        }
    }
    CVReturn released = CVPixelBufferUnlockBaseAddress(pixel, kCVPixelBufferLock_ReadOnly);
    return y && uv && released == kCVReturnSuccess;
}
