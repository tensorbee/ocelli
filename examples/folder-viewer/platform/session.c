#include "planes.h"

#include <VideoToolbox/VideoToolbox.h>
#include <pthread.h>

typedef struct {
    pthread_mutex_t lock;
    OSStatus status;
    size_t outputs;
    CMTime pts;
    CVPixelBufferRef pixel;
} OutputSlot;

static void receive_output(void *session_ref, void *packet_ref, OSStatus status,
                           VTDecodeInfoFlags flags, CVImageBufferRef image, CMTime pts, CMTime duration) {
    (void)session_ref;
    (void)duration;
    OutputSlot *slot = packet_ref;
    pthread_mutex_lock(&slot->lock);
    ++slot->outputs;
    if (slot->outputs == 1) {
        slot->status = status == noErr && (flags & kVTDecodeInfo_FrameDropped)
            ? kVTVideoDecoderBadDataErr : status;
        slot->pts = pts;
        if (image) slot->pixel = CVPixelBufferRetain(image);
    }
    pthread_mutex_unlock(&slot->lock);
}

OSStatus ocelli_vt_open(CMVideoFormatDescriptionRef format, OSType pixel_format,
                        VTDecompressionSessionRef *out) {
    *out = NULL;
    const void *hardware_keys[] = { kVTVideoDecoderSpecification_RequireHardwareAcceleratedVideoDecoder };
    const void *hardware_values[] = { kCFBooleanTrue };
    CFDictionaryRef hardware = CFDictionaryCreate(NULL, hardware_keys, hardware_values, 1,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    CFNumberRef number = CFNumberCreate(NULL, kCFNumberSInt32Type, &pixel_format);
    CFDictionaryRef empty = CFDictionaryCreate(NULL, NULL, NULL, 0,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    const void *pixel_keys[] = { kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferIOSurfacePropertiesKey };
    const void *pixel_values[] = { number, empty };
    CFDictionaryRef pixel = hardware && number && empty ? CFDictionaryCreate(NULL, pixel_keys, pixel_values, 2,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks) : NULL;
    const VTDecompressionOutputCallbackRecord callback = { receive_output, NULL };
    VTDecompressionSessionRef session = NULL;
    OSStatus result = pixel ? VTDecompressionSessionCreate(NULL, format, hardware, pixel, &callback, &session)
                            : kVTAllocationFailedErr;
    if (pixel) CFRelease(pixel);
    if (empty) CFRelease(empty);
    if (number) CFRelease(number);
    if (hardware) CFRelease(hardware);
    if (result != noErr) return result;
    CFTypeRef using_hardware = NULL;
    result = VTSessionCopyProperty(session, kVTDecompressionPropertyKey_UsingHardwareAcceleratedVideoDecoder,
                                   NULL, &using_hardware);
    const bool active = result == noErr && using_hardware && CFEqual(using_hardware, kCFBooleanTrue);
    if (using_hardware) CFRelease(using_hardware);
    if (!active) {
        VTDecompressionSessionInvalidate(session);
        CFRelease(session);
        return result == noErr ? kVTVideoDecoderUnsupportedDataFormatErr : result;
    }
    *out = session;
    return noErr;
}

OSStatus ocelli_vt_submit(VTDecompressionSessionRef session, CMSampleBufferRef packet,
                          CVPixelBufferRef *pixel, CMTime *pts) {
    *pixel = NULL;
    *pts = kCMTimeInvalid;
    OutputSlot slot = { .lock = PTHREAD_MUTEX_INITIALIZER, .status = noErr };
    VTDecodeInfoFlags info = 0;
    OSStatus result = VTDecompressionSessionDecodeFrame(session, packet, 0, &slot, &info);
    // The SDK guarantees the callback finishes before this return with both
    // async and temporal flags clear. The slot has no borrow from Rust.
    if (result == noErr && (info & kVTDecodeInfo_Asynchronous)) {
        VTDecompressionSessionWaitForAsynchronousFrames(session);
        result = kVTVideoDecoderBadDataErr;
    }
    pthread_mutex_lock(&slot.lock);
    // A caller must qualify and skip a RASL it cannot decode. Here a
    // submitted packet is expected to yield one readable surface.
    if (result == noErr) {
        result = slot.outputs == 1 ? slot.status : kVTVideoDecoderBadDataErr;
        if (result == noErr && !slot.pixel) result = kVTVideoDecoderBadDataErr;
    }
    if (result == noErr) {
        *pixel = slot.pixel;
        *pts = slot.pts;
    } else if (slot.pixel) {
        CVPixelBufferRelease(slot.pixel);
    }
    pthread_mutex_unlock(&slot.lock);
    pthread_mutex_destroy(&slot.lock);
    return result;
}
