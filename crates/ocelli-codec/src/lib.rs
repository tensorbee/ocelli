//! Decoder registry and codec adapters, registered at runtime.
//!
//! Targets: wasm32 yes, native yes. See `docs/hld/03-architecture-and-crates.md`.

#![doc(test(attr(forbid(unsafe_code))))]

#[cfg(feature = "image")]
mod htj2k;
#[cfg(feature = "image")]
mod jpeg;
#[cfg(feature = "image")]
mod jpeg2000;
#[cfg(feature = "image")]
mod jpegls;
#[cfg(feature = "image")]
mod jpegxl;
#[cfg(feature = "image")]
mod jpegxl_icc;
mod native;
mod registry;
mod rle;
#[cfg(feature = "image")]
mod sample_convert;
#[cfg(feature = "video")]
pub mod video;

#[cfg(feature = "image")]
pub use htj2k::{Htj2kDecoder, register_htj2k_decoders};
#[cfg(feature = "image")]
pub use jpeg::{JpegDecoder, register_jpeg_decoders};
#[cfg(feature = "image")]
pub use jpeg2000::{Jpeg2000Decoder, register_jpeg2000_decoders};
#[cfg(feature = "image")]
pub use jpegls::{JpegLsDecoder, register_jpegls_decoders};
#[cfg(feature = "image")]
pub use jpegxl::{JpegXlDecoder, quantise_lossy_sample, register_jpegxl_decoders};
pub use native::{NativeFrameIndex, RawDecoder, register_native_and_rle_decoders};
pub use rle::RleDecoder;

pub use registry::{
    Capability, CodecError, DecodePhotometricInterpretation, DecodeRefusal, DecodeSampleLayout,
    Decoder, FrameDesc, FrameDescError, FrameDescInput, JpegLsPreset, KNOWN_TRANSFER_SYNTAXES,
    PixelDataVr, PixelRepresentation, Registry, RegistryError,
};

/// The crate's own name.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    #[test]
    fn crate_declares_its_own_name() {
        assert_eq!(super::CRATE_NAME, env!("CARGO_PKG_NAME"));
        assert!(super::CRATE_NAME.starts_with("ocelli"));
    }
}
