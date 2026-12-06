//! Private probe for sharing the browser decode package with the volume worker.
use ocelli_codec::{FrameDesc, PixelDataVr, PixelRepresentation};

// The stage and residency limits keep their existing owners. This bound
// limits each cross-module buffer to the size the volume route can own.
pub(crate) const VOLUME_BYTES: u64 = 256 * 1024 * 1024;

fn frame_buffer(length: usize) -> Option<Vec<u8>> {
    if u64::try_from(length).ok()? > VOLUME_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(length).ok()?;
    if u64::try_from(bytes.capacity()).ok()? > VOLUME_BYTES {
        return None;
    }
    bytes.resize(length, 0);
    Some(bytes)
}

#[cfg(feature = "volume-worker")]
fn description_fields(desc: &FrameDesc) -> [u16; 8] {
    [
        desc.rows(),
        desc.columns(),
        desc.samples_per_pixel(),
        desc.bits_allocated(),
        desc.bits_stored(),
        desc.high_bit(),
        u16::from(desc.pixel_representation() == PixelRepresentation::Signed),
        u16::from(desc.pixel_data_vr() == PixelDataVr::Ow),
    ]
}

#[cfg(feature = "decode-worker")]
mod decode {
    use super::{FrameDesc, PixelDataVr, PixelRepresentation, frame_buffer};
    use crate::decode_support::build_registry;
    use ocelli_codec::{Capability, FrameDescInput, Registry};
    use std::cell::RefCell;
    use wasm_bindgen::prelude::*;

    thread_local! {
        static REGISTRY: RefCell<Option<Registry>> = const { RefCell::new(None) };
        static FRAME: RefCell<Frame> = const { RefCell::new(Frame::Empty) };
    }

    enum Frame {
        Empty,
        Encoded { bytes: Vec<u8>, written: usize },
        Decoded(Vec<u8>),
    }

    #[wasm_bindgen(js_name = beginVolumeFrame)]
    pub fn begin_volume_frame(length: u32) -> bool {
        FRAME.with_borrow_mut(|slot| {
            if !matches!(slot, Frame::Empty) {
                return false;
            }
            let Some(bytes) = usize::try_from(length).ok().and_then(frame_buffer) else {
                return false;
            };
            *slot = Frame::Encoded { bytes, written: 0 };
            true
        })
    }

    #[wasm_bindgen(js_name = appendVolumeFragment)]
    pub fn append_volume_fragment(source: &js_sys::Uint8Array) -> bool {
        FRAME.with_borrow_mut(|slot| {
            let Frame::Encoded { bytes, written } = slot else {
                return false;
            };
            let Some(end) = usize::try_from(source.length())
                .ok()
                .and_then(|len| written.checked_add(len))
            else {
                return false;
            };
            let Some(destination) = bytes.get_mut(*written..end) else {
                return false;
            };
            source.copy_to(destination);
            *written = end;
            true
        })
    }

    #[wasm_bindgen(js_name = copyVolumeFrame)]
    pub fn copy_volume_frame(destination: &js_sys::Uint8Array) -> bool {
        FRAME.with_borrow_mut(|slot| {
            let Frame::Decoded(bytes) = core::mem::replace(slot, Frame::Empty) else {
                return false;
            };
            if usize::try_from(destination.length()) != Ok(bytes.len()) {
                return false;
            }
            destination.copy_from(&bytes);
            true
        })
    }

    #[wasm_bindgen(js_name = discardVolumeFrame)]
    pub fn discard_volume_frame() {
        FRAME.with_borrow_mut(|slot| *slot = Frame::Empty);
    }

    fn with_registry<T>(call: impl FnOnce(&Registry) -> T) -> Option<T> {
        REGISTRY.with_borrow_mut(|slot| {
            if slot.is_none() {
                *slot = Some(build_registry().ok()?);
            }
            slot.as_ref().map(call)
        })
    }

    #[wasm_bindgen(js_name = volumeCodecAvailable)]
    pub fn volume_codec_available(uid: &str) -> bool {
        with_registry(|registry| registry.capability(uid) == Capability::Available).unwrap_or(false)
    }

    #[wasm_bindgen(js_name = decodeVolumeFrame)]
    pub fn decode_volume_frame(uid: &str, fields: &[u16], photo: &str) -> bool {
        FRAME.with_borrow_mut(|slot| {
            let Frame::Encoded { bytes, written } = core::mem::replace(slot, Frame::Empty) else {
                return false;
            };
            if written != bytes.len() {
                return false;
            }
            let Some(result) = decode(uid, bytes, fields, photo) else {
                return false;
            };
            *slot = Frame::Decoded(result);
            true
        })
    }

    fn decode(uid: &str, input: Vec<u8>, fields: &[u16], photo: &str) -> Option<Vec<u8>> {
        let &[
            rows,
            columns,
            samples,
            allocated,
            stored,
            high,
            signed,
            pixel_vr,
        ] = fields
        else {
            return None;
        };
        let desc = FrameDesc::new(FrameDescInput {
            rows,
            columns,
            samples_per_pixel: samples,
            bits_allocated: allocated,
            bits_stored: stored,
            high_bit: high,
            pixel_representation: match signed {
                0 => PixelRepresentation::Unsigned,
                1 => PixelRepresentation::Signed,
                _ => return None,
            },
            pixel_data_vr: match pixel_vr {
                0 => PixelDataVr::Ob,
                1 => PixelDataVr::Ow,
                _ => return None,
            },
            photometric_interpretation: photo.to_owned(),
        })
        .ok()?;
        let mut result = frame_buffer(desc.output_len())?;
        with_registry(|registry| registry.decode(uid, &input, &desc, &mut result))?.ok()?;
        Some(result)
    }
}

#[cfg(feature = "volume-worker")]
mod volume {
    use super::{FrameDesc, description_fields, frame_buffer};
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = globalThis, js_name = ocelliVolumeCodecAvailability)]
        pub fn codec_availability(uid: &str) -> u32;

        #[wasm_bindgen(catch, js_namespace = globalThis, js_name = ocelliBeginVolumeFrame)]
        fn begin_frame(length: u32) -> Result<bool, JsValue>;

        #[wasm_bindgen(catch, js_namespace = globalThis, js_name = ocelliAppendVolumeFragment)]
        fn append_fragment(bytes: &[u8]) -> Result<bool, JsValue>;

        #[wasm_bindgen(catch, js_namespace = globalThis, js_name = ocelliDecodeVolumeFrame)]
        fn decode_pending(uid: &str, fields: &[u16], photo: &str) -> Result<bool, JsValue>;

        #[wasm_bindgen(catch, js_namespace = globalThis, js_name = ocelliCopyVolumeFrame)]
        fn copy_frame(destination: &mut [u8]) -> Result<bool, JsValue>;

        #[wasm_bindgen(catch, js_namespace = globalThis, js_name = ocelliDiscardVolumeFrame)]
        fn discard_frame() -> Result<(), JsValue>;
    }

    pub fn decode(uid: &str, fragments: &[&[u8]], desc: &FrameDesc) -> Option<Vec<u8>> {
        let length = fragments
            .iter()
            .try_fold(0, |total: usize, part| total.checked_add(part.len()))?;
        if !begin_frame(u32::try_from(length).ok()?).ok()? {
            return None;
        }
        let frame = (|| {
            for part in fragments {
                if !append_fragment(part).ok()? {
                    return None;
                }
            }
            if !decode_pending(
                uid,
                &description_fields(desc),
                desc.photometric_interpretation(),
            )
            .ok()?
            {
                return None;
            }
            // The shared decoder has released its encoded buffer before
            // the volume assembler allocates its decoded destination.
            let mut bytes = frame_buffer(desc.output_len())?;
            copy_frame(&mut bytes).ok()?.then_some(bytes)
        })();
        if frame.is_none() {
            let _ = discard_frame();
        }
        frame
    }
}

#[cfg(feature = "volume-worker")]
pub use volume::{codec_availability, decode as decode_frame};
