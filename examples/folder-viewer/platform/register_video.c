#include "native_video_abi.h"
#include "planes.h"
#include <VideoToolbox/VideoToolbox.h>
#include <stdlib.h>

OSStatus ocelli_vt_open(CMVideoFormatDescriptionRef format, OSType pixel_format,
                        VTDecompressionSessionRef *out);
OSStatus ocelli_vt_submit(VTDecompressionSessionRef session, CMSampleBufferRef packet,
                          CVPixelBufferRef *pixel, CMTime *pts);

typedef struct {
    VTDecompressionSessionRef session;
    CMVideoFormatDescriptionRef format;
    size_t surface_bound;
} VideoOwner;

static OSType surface_format(NativeVideoConfig_t config) {
    switch (config.chroma_depth) {
    case 8:
        return config.full_range ? kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
                                 : kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange;
    case 10:
        return config.full_range ? kCVPixelFormatType_420YpCbCr10BiPlanarFullRange
                                 : kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange;
    default:
        return 0;
    }
}

static void close_video(size_t handle) {
    VideoOwner *owner = (VideoOwner *)(uintptr_t)handle;
    VTDecompressionSessionInvalidate(owner->session);
    CFRelease(owner->session);
    CFRelease(owner->format);
    free(owner);
}

// Inspect the output pool configured for this session, including its
// row alignment and allocation padding. An unavailable pool cannot
// support admission. Every output must also fit the admitted allocation.
static OSStatus read_surface_bound(VTDecompressionSessionRef session, size_t *bound) {
    *bound = 0;
    CFTypeRef property = NULL;
    const OSStatus result = VTSessionCopyProperty(session,
        kVTDecompressionPropertyKey_PixelBufferPool, NULL, &property);
    if (result != noErr || !property || CFGetTypeID(property) != CVPixelBufferPoolGetTypeID()) {
        if (property) CFRelease(property);
        return kVTVideoDecoderUnsupportedDataFormatErr;
    }
    CVPixelBufferRef probe = NULL;
    const CVReturn allocated = CVPixelBufferPoolCreatePixelBuffer(NULL,
        (CVPixelBufferPoolRef)property, &probe);
    CFRelease(property);
    if (allocated != kCVReturnSuccess) {
        if (probe) CVPixelBufferRelease(probe);
        return allocated == kCVReturnAllocationFailed ? kVTAllocationFailedErr
                                                     : kVTVideoDecoderUnsupportedDataFormatErr;
    }
    *bound = ocelli_vt_storage(probe);
    if (probe) CVPixelBufferRelease(probe);
    return *bound != 0 ? noErr : kVTVideoDecoderUnsupportedDataFormatErr;
}

static NativeVideoOpened_t open_video(NativeVideoConfig_t config, VideoParameterSets_t sets) {
    const OSType pixel_format = surface_format(config);
    const bool h264 = config.codec == 1;
    const bool hevc = config.codec == 2;
    if ((!h264 && !hevc) || pixel_format == 0 || config.full_range > 1) {
        return (NativeVideoOpened_t){ .status = kVTVideoDecoderUnsupportedDataFormatErr };
    }
    if (!sets.ptr || sets.len < (h264 ? 2u : 3u)
        || !(config.nal_length_size == 1 || config.nal_length_size == 2 || config.nal_length_size == 4)) {
        return (NativeVideoOpened_t){ .status = kVTVideoDecoderBadDataErr };
    }
    const CMVideoCodecType codec = h264 ? kCMVideoCodecType_H264 : kCMVideoCodecType_HEVC;
    if (!VTIsHardwareDecodeSupported(codec)) {
        return (NativeVideoOpened_t){ .status = kVTVideoDecoderUnsupportedDataFormatErr };
    }
    const uint8_t **pointers = calloc(sets.len, sizeof(*pointers));
    size_t *lengths = calloc(sets.len, sizeof(*lengths));
    if (!pointers || !lengths) {
        free(pointers);
        free(lengths);
        return (NativeVideoOpened_t){ .status = kVTAllocationFailedErr };
    }
    for (size_t i = 0; i < sets.len; ++i) {
        pointers[i] = sets.ptr[i].ptr;
        lengths[i] = sets.ptr[i].len;
    }
    CMVideoFormatDescriptionRef format = NULL;
    OSStatus result = h264
        ? CMVideoFormatDescriptionCreateFromH264ParameterSets(NULL, sets.len, pointers, lengths,
                                                             config.nal_length_size, &format)
        : CMVideoFormatDescriptionCreateFromHEVCParameterSets(NULL, sets.len, pointers, lengths,
                                                             config.nal_length_size, NULL, &format);
    free(pointers);
    free(lengths);
    if (result != noErr) return (NativeVideoOpened_t){ .status = result };

    VideoOwner *owner = malloc(sizeof(*owner));
    if (!owner) {
        CFRelease(format);
        return (NativeVideoOpened_t){ .status = kVTAllocationFailedErr };
    }
    result = ocelli_vt_open(format, pixel_format, &owner->session);
    if (result != noErr) {
        free(owner);
        CFRelease(format);
        return (NativeVideoOpened_t){ .status = result };
    }
    owner->format = format;
    result = read_surface_bound(owner->session, &owner->surface_bound);
    if (result != noErr) {
        close_video((uintptr_t)owner);
        return (NativeVideoOpened_t){ .status = result };
    }
    return (NativeVideoOpened_t){
        .status = noErr, .session = (uintptr_t)owner, .surface_bound = owner->surface_bound
    };
}

static NativeVideoOutput_t submit_video(size_t handle, VideoBytes_t bytes, NativeVideoTime_t time) {
    if (!handle || !bytes.ptr || !bytes.len || time.scale <= 0) {
        return (NativeVideoOutput_t){ .status = kVTVideoDecoderBadDataErr };
    }
    VideoOwner *owner = (VideoOwner *)(uintptr_t)handle;
    // CoreMedia owns this compressed packet, including across retention by the SDK.
    CMBlockBufferRef block = NULL;
    OSStatus result = CMBlockBufferCreateWithMemoryBlock(NULL, NULL, bytes.len, NULL, NULL,
        0, bytes.len, kCMBlockBufferAssureMemoryNowFlag, &block);
    if (result != noErr) return (NativeVideoOutput_t){ .status = result };
    result = CMBlockBufferReplaceDataBytes(bytes.ptr, block, 0, bytes.len);
    CMSampleBufferRef sample = NULL;
    if (result == noErr) {
        const CMSampleTimingInfo timing = {kCMTimeInvalid, CMTimeMake(time.ticks, time.scale), kCMTimeInvalid};
        result = CMSampleBufferCreateReady(NULL, block, owner->format, 1, 1, &timing, 1, &bytes.len, &sample);
    }
    CFRelease(block);
    if (result != noErr) return (NativeVideoOutput_t){ .status = result };

    CVPixelBufferRef output = NULL;
    CMTime pts;
    result = ocelli_vt_submit(owner->session, sample, &output, &pts);
    CFRelease(sample);
    if (result != noErr || !output) {
        return (NativeVideoOutput_t){ .status = result == noErr ? kVTVideoDecoderBadDataErr : result };
    }
    const size_t allocated = ocelli_vt_storage(output);
    if (allocated == 0 || allocated > owner->surface_bound
        || !CMTIME_IS_NUMERIC(pts) || pts.epoch != 0) {
        CVPixelBufferRelease(output);
        return (NativeVideoOutput_t){ .status = kVTVideoDecoderBadDataErr };
    }
    return (NativeVideoOutput_t){
        .status = noErr, .surface = (uintptr_t)output,
        .time = { .ticks = pts.value, .scale = pts.timescale },
        .allocated = allocated
    };
}

static uint8_t copy_crop(size_t handle, NativeVideoConfig_t config,
                         NativeVideoCrop_t crop, OutputBytes_t output) {
    CVPixelBufferRef pixel = (CVPixelBufferRef)(uintptr_t)handle;
    if (!pixel || crop.left > crop.coded_width || crop.width > crop.coded_width - crop.left
        || crop.top > crop.coded_height || crop.height > crop.coded_height - crop.top) {
        return false;
    }
    const size_t width = CVPixelBufferGetWidth(pixel);
    const size_t height = CVPixelBufferGetHeight(pixel);
    const bool coded = width == crop.coded_width && height == crop.coded_height;
    // A decoder may remove right and bottom padding. An offset visible
    // rectangle requires the original coded dimensions to locate it.
    const bool visible = crop.left == 0 && crop.top == 0
        && width == crop.width && height == crop.height;
    if (!coded && !visible) return false;
    return ocelli_vt_copy(pixel, config.chroma_depth, config.full_range != 0,
        crop.left, crop.top, crop.width, crop.height, output.ptr, output.len);
}

static void release_surface(size_t handle) {
    CVPixelBufferRelease((CVPixelBufferRef)(uintptr_t)handle);
}

__attribute__((constructor))
static void register_video(void) {
    const NativeVideoAdapter_t adapter = { open_video, submit_video, copy_crop, release_surface, close_video };
    (void)ocelli_folder_register_native_video(adapter);
}
