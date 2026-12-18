#include "native_video_abi.h"
#include "va_decode.h"

__attribute__((constructor))
static void register_va_video(void)
{
    const NativeVideoAdapter_t adapter = {
        ocelli_va_open, ocelli_va_submit, ocelli_va_copy_crop,
        ocelli_va_release_surface, ocelli_va_close
    };
    (void)ocelli_folder_register_native_video(adapter);
}
