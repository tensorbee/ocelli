//! Extraction of DICOM stored values from decoded sample containers.

use ocelli_core::Stored;

use crate::{ImageDimensions, PixelError};

/// Byte order of decoded native sample containers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByteOrder {
    /// Least significant byte first.
    LittleEndian,
    /// Most significant byte first.
    BigEndian,
}

/// Pixel Representation from the Image Pixel module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelRepresentation {
    /// Unsigned integer samples.
    Unsigned,
    /// Two's-complement signed integer samples.
    Signed,
}

/// Planar Configuration for uncompressed three-sample pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanarConfiguration {
    /// RGBRGB sample order.
    Interleaved,
    /// RRR, then GGG, then BBB sample order.
    Planar,
}

/// Photometric Interpretation retained as evidence on the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhotometricInterpretation {
    /// Minimum stored value is displayed white at the presentation stage.
    Monochrome1,
    /// Minimum stored value is displayed black.
    Monochrome2,
    /// Stored values index palette colour LUTs.
    PaletteColor,
    /// RGB colour samples.
    Rgb,
    /// Full-range YCbCr.
    YbrFull,
    /// Full-range YCbCr with 4:2:2 source sampling.
    YbrFull422,
    /// Video-range YCbCr with 4:2:2 source sampling.
    YbrPartial422,
    /// Video-range YCbCr with 4:2:0 source sampling, the photometric
    /// interpretation of the PS3.5 8.2 video transfer syntaxes, F-241.
    /// Encapsulated only, PS3.5 8.2, and converted from the three decoded
    /// planes rather than stored samples.
    YbrPartial420,
    /// JPEG 2000 irreversible colour transform evidence.
    YbrIct,
    /// JPEG 2000 reversible colour transform evidence.
    YbrRct,
    /// JPEG XL XYB evidence. PS3.3 C.7.6.3.1.2 gives no matrix, so the codec owns the conversion.
    Xyb,
}

impl PhotometricInterpretation {
    const fn expected_samples(self) -> u8 {
        match self {
            Self::Monochrome1 | Self::Monochrome2 | Self::PaletteColor => 1,
            Self::Rgb
            | Self::YbrFull
            | Self::YbrFull422
            | Self::YbrPartial422
            | Self::YbrPartial420
            | Self::YbrIct
            | Self::YbrRct
            | Self::Xyb => 3,
        }
    }
}

/// Validated sample count, photometric interpretation and planar layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleLayout {
    /// Number of samples per pixel.
    samples_per_pixel: u8,
    /// Photometric Interpretation, including MONOCHROME1 evidence.
    photometric_interpretation: PhotometricInterpretation,
    /// Planar Configuration for three-sample uncompressed data.
    planar_configuration: Option<PlanarConfiguration>,
}

impl SampleLayout {
    /// Validate Samples per Pixel and Planar Configuration against photometric evidence.
    pub const fn new(
        samples_per_pixel: u8,
        photometric_interpretation: PhotometricInterpretation,
        planar_configuration: Option<PlanarConfiguration>,
    ) -> Result<Self, PixelError> {
        if samples_per_pixel != photometric_interpretation.expected_samples() {
            return Err(PixelError::InvalidSamplesPerPixel);
        }
        if (samples_per_pixel == 1 && planar_configuration.is_some())
            || (samples_per_pixel == 3 && planar_configuration.is_none())
            || (matches!(
                photometric_interpretation,
                PhotometricInterpretation::YbrFull422
                    | PhotometricInterpretation::YbrPartial422
                    | PhotometricInterpretation::YbrPartial420
            ) && !matches!(planar_configuration, Some(PlanarConfiguration::Interleaved)))
        {
            return Err(PixelError::InvalidPlanarConfiguration);
        }
        Ok(Self {
            samples_per_pixel,
            photometric_interpretation,
            planar_configuration,
        })
    }

    /// Number of samples per pixel.
    pub const fn samples_per_pixel(self) -> u8 {
        self.samples_per_pixel
    }

    /// Photometric Interpretation retained for later presentation or colour stages.
    pub const fn photometric_interpretation(self) -> PhotometricInterpretation {
        self.photometric_interpretation
    }

    /// Planar Configuration for three-sample uncompressed data.
    pub const fn planar_configuration(self) -> Option<PlanarConfiguration> {
        self.planar_configuration
    }

    /// Stored samples on the wire for each pixel.
    ///
    /// This is **not** Samples per Pixel for a 4:2:2 photometric
    /// interpretation. PS3.3 C.7.6.3.1.2 subsamples the chroma two to one
    /// horizontally and stores each pair of pixels as `Y1 Y2 Cb Cr`, so a
    /// frame is `Rows * Columns * 2` bytes and not `* 3`. Samples per Pixel
    /// stays 3, because that is what the data set carries and what
    /// [`SampleLayout::new`] validated.
    ///
    /// The 4:2:0 video space has no stored form at all, PS3.5 8.2, so its
    /// answer is Samples per Pixel's 3 only to stay total, the same rule
    /// [`crate::ColorTransform::accept_source`] refuses the space by. A
    /// reader that sizes a buffer from Samples per Pixel alone over-reads by
    /// half a frame on a 4:2:2 space, which is the trap
    /// `scripts/tests/test_corpus_synth.py::test_ybr_full_422_frame_is_two_bytes_per_pixel`
    /// asserts about the corpus.
    ///
    /// **Public despite having no caller outside this crate today.** The
    /// alternative leaves [`SampleLayout::samples_per_pixel`] as the only
    /// public answer to "how many stored samples does a pixel have", and that
    /// answer is wrong for exactly the two interpretations where getting it
    /// wrong over-reads. A correct fact that is hard to reach loses to an
    /// incorrect one that is easy to reach.
    pub const fn stored_samples_per_pixel(self) -> u8 {
        match self.photometric_interpretation {
            PhotometricInterpretation::YbrFull422 | PhotometricInterpretation::YbrPartial422 => 2,
            _ => self.samples_per_pixel,
        }
    }

    /// Whether the photometric interpretation subsamples chroma, the same
    /// three spaces the colour stage's `ColorSpace::is_subsampled` names.
    /// The 4:2:0 video space is one of them, so an odd Columns is refused for
    /// it like the 4:2:2 ones, [`SampleLayout::new`] keeping it interleaved.
    const fn is_subsampled(self) -> bool {
        matches!(
            self.photometric_interpretation,
            PhotometricInterpretation::YbrFull422
                | PhotometricInterpretation::YbrPartial422
                | PhotometricInterpretation::YbrPartial420
        )
    }
}

/// Validated sample-container width, meaningful bits and signedness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredBits {
    /// Container width in bits.
    bits_allocated: u8,
    /// Number of meaningful stored bits.
    bits_stored: u8,
    /// Most significant meaningful bit position.
    high_bit: u8,
    /// Signedness of stored samples.
    pixel_representation: PixelRepresentation,
}

impl StoredBits {
    /// Validate Bits Allocated, Bits Stored, High Bit and Pixel Representation.
    pub const fn new(
        bits_allocated: u8,
        bits_stored: u8,
        high_bit: u8,
        pixel_representation: PixelRepresentation,
    ) -> Result<Self, PixelError> {
        if !matches!(bits_allocated, 8 | 16 | 32) {
            return Err(PixelError::UnsupportedBitsAllocated);
        }
        if bits_stored == 0 || bits_stored > bits_allocated {
            return Err(PixelError::InvalidBitsStored);
        }
        if high_bit != bits_stored - 1 {
            return Err(PixelError::InvalidHighBit);
        }
        Ok(Self {
            bits_allocated,
            bits_stored,
            high_bit,
            pixel_representation,
        })
    }

    /// Container width in bits.
    pub const fn bits_allocated(self) -> u8 {
        self.bits_allocated
    }

    /// Number of meaningful stored bits.
    pub const fn bits_stored(self) -> u8 {
        self.bits_stored
    }

    /// Most significant meaningful bit position.
    pub const fn high_bit(self) -> u8 {
        self.high_bit
    }

    /// Signedness of stored samples.
    pub const fn pixel_representation(self) -> PixelRepresentation {
        self.pixel_representation
    }

    /// [`Word16`] when Bits Allocated is 16, so one sample is exactly one
    /// word and [`StoredPixelDescription::unpack`] reads it word by word.
    ///
    /// `None` for the 8-bit and 32-bit containers, which keep the generic
    /// per-container path. High Bit is Bits Stored minus one for every value
    /// this type accepts, [`Self::new`], so the mask and the sign extension
    /// both fit the word: the mask is Bits Stored ones and the extension
    /// subtracts `1 << Bits Stored`, at most 65,536, from a masked value of
    /// at most 65,535.
    const fn word16(self) -> Option<Word16> {
        if self.bits_allocated != 16 {
            return None;
        }
        Some(Word16 {
            mask: if self.bits_stored == 16 {
                u16::MAX
            } else {
                (1_u16 << self.bits_stored) - 1
            },
            sign_bit: 1_u16 << (self.bits_stored - 1),
            bits_stored: self.bits_stored,
            signed: matches!(self.pixel_representation, PixelRepresentation::Signed),
        })
    }

    /// Bits that carry the stored sample, PS3.3 C.7.6.3.
    ///
    /// High Bit is Bits Stored minus one for every value this type accepts,
    /// so the shift is zero. The mask still drops container bits above Bits
    /// Stored.
    #[must_use]
    pub fn meaningful_bits(self, raw: u32) -> u32 {
        let shift = u32::from(self.high_bit + 1 - self.bits_stored);
        let mask = if self.bits_stored == 32 {
            u32::MAX
        } else {
            (1_u32 << u32::from(self.bits_stored)) - 1
        };
        (raw >> shift) & mask
    }

    /// Stored value of one container, PS3.3 C.7.6.3.
    ///
    /// Unsigned samples are the masked bits. Signed samples are extended from
    /// the highest stored bit.
    #[must_use = "a stored sample the caller drops is a pixel that was read and not used"]
    pub fn stored_sample(self, raw: u32) -> Result<f32, PixelError> {
        let value = self.meaningful_bits(raw);
        if self.pixel_representation == PixelRepresentation::Signed {
            let sign_bit = 1_u32 << u32::from(self.bits_stored - 1);
            let signed = if value & sign_bit == 0 {
                i64::from(value)
            } else {
                i64::from(value) - (1_i64 << u32::from(self.bits_stored))
            };
            signed_to_f32(signed)
        } else {
            Ok(unsigned_to_f32(value))
        }
    }
}

/// The container-aligned 16-bit shape, resolved once from [`StoredBits`].
///
/// Bits Allocated 16 makes every sample exactly one word, the shape of a raw
/// CT slice, so the mask and the sign extension are word constants and
/// [`StoredPixelDescription::unpack`] reads the frame without the generic
/// per-container dispatch. Every other shape stays on the generic path.
#[derive(Clone, Copy)]
struct Word16 {
    /// Container bits above Bits Stored, PS3.3 C.7.6.3.
    mask: u16,
    /// The highest stored bit, `1 << (Bits Stored - 1)`.
    sign_bit: u16,
    /// Bits Stored, the exponent the signed extension subtracts.
    bits_stored: u8,
    /// Whether a sample is extended from `sign_bit`.
    signed: bool,
}

impl Word16 {
    /// One word's stored value: the mask and the sign extension
    /// [`StoredBits::stored_sample`] applies, through the same conversions.
    ///
    /// The unsigned value is [`unsigned_to_f32`] of the masked word. The
    /// signed one extends from the highest stored bit exactly as the generic
    /// path's `i64` subtraction does, and then takes the same magnitude
    /// through [`unsigned_to_f32`], negated for a negative sample. A 16-bit
    /// container's magnitude is at most 32,768, so the `u32` conversion the
    /// generic path carries cannot fail here.
    fn stored_sample(self, raw: u16) -> f32 {
        let value = raw & self.mask;
        if !self.signed {
            return unsigned_to_f32(u32::from(value));
        }
        let extended = if value & self.sign_bit == 0 {
            i32::from(value)
        } else {
            i32::from(value) - (1_i32 << u32::from(self.bits_stored))
        };
        let magnitude = unsigned_to_f32(extended.unsigned_abs());
        if extended < 0 { -magnitude } else { magnitude }
    }

    /// Unpack one word per sample into the destination, in the destination's
    /// own order.
    ///
    /// [`StoredPixelDescription::unpack`] checked both lengths before calling
    /// this, so the word count is the sample count and the byte remainder is
    /// empty.
    fn unpack_into(self, source: &[u8], byte_order: ByteOrder, destination: &mut [Stored]) {
        let (words, _) = source.as_chunks::<2>();
        for (word, output) in words.iter().zip(destination.iter_mut()) {
            let raw = match byte_order {
                ByteOrder::LittleEndian => u16::from_le_bytes(*word),
                ByteOrder::BigEndian => u16::from_be_bytes(*word),
            };
            *output = Stored(self.stored_sample(raw));
        }
    }
}

/// Count of [`StoredPixelDescription::unpack`] calls that took the 16-bit
/// word loop. Test only, so the shipped word loop carries no counter and no
/// atomic operation.
#[cfg(test)]
static WORD16_UNPACKS: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

/// Validated Image Pixel evidence for one decoded frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredPixelDescription {
    /// Rows and Columns.
    pub dimensions: ImageDimensions,
    /// Sample and photometric layout.
    pub layout: SampleLayout,
    /// Stored sample-container description.
    pub bits: StoredBits,
}

impl StoredPixelDescription {
    /// Assemble separately validated Image Pixel evidence.
    pub const fn new(dimensions: ImageDimensions, layout: SampleLayout, bits: StoredBits) -> Self {
        Self {
            dimensions,
            layout,
            bits,
        }
    }

    /// Number of stored samples in one frame.
    ///
    /// Sized from [`SampleLayout::stored_samples_per_pixel`] rather than from
    /// Samples per Pixel, so a 4:2:2 frame is two per pixel and not three.
    ///
    /// # Errors
    ///
    /// [`PixelError::SubsampledChromaAlignment`] when Columns is odd and the
    /// photometric interpretation subsamples chroma, because half a
    /// `Y1 Y2 Cb Cr` group cannot be stored. Reported before any length
    /// arithmetic, so no buffer is sized from a count that does not exist.
    /// [`PixelError::LengthOverflow`] when the frame does not fit `usize`.
    pub fn sample_count(&self) -> Result<usize, PixelError> {
        if self.layout.is_subsampled() && !self.dimensions.columns().is_multiple_of(2) {
            return Err(PixelError::SubsampledChromaAlignment);
        }
        let pixels = usize::try_from(self.dimensions.rows())
            .map_err(|_| PixelError::LengthOverflow)?
            .checked_mul(
                usize::try_from(self.dimensions.columns())
                    .map_err(|_| PixelError::LengthOverflow)?,
            )
            .ok_or(PixelError::LengthOverflow)?;
        pixels
            .checked_mul(usize::from(self.layout.stored_samples_per_pixel()))
            .ok_or(PixelError::LengthOverflow)
    }

    /// Unpack one frame into caller-provided stored-value storage.
    ///
    /// Both lengths are checked before the first destination element is
    /// written. Bits Stored are masked and signed samples are extended from
    /// `BitsStored - 1`, as required by PS3.3 C.7.6.3.
    ///
    /// A 16-bit container, the common shape of a raw CT slice, reads through
    /// the private `Word16` word loop. Every other shape reads through
    /// `unpack_generic`, one container at a time. The two agree on every
    /// value, which `every_sixteen_bit_container_unpacks_identically` proves
    /// exhaustively.
    pub fn unpack(
        &self,
        source: &[u8],
        byte_order: ByteOrder,
        destination: &mut [Stored],
    ) -> Result<(), PixelError> {
        let sample_count = self.sample_count()?;
        if destination.len() != sample_count {
            return Err(PixelError::DestinationLength);
        }
        let bytes_per_sample = usize::from(self.bits.bits_allocated() / 8);
        let source_length = sample_count
            .checked_mul(bytes_per_sample)
            .ok_or(PixelError::LengthOverflow)?;
        if source.len() != source_length {
            return Err(PixelError::SourceLength);
        }

        match self.bits.word16() {
            Some(word) => {
                #[cfg(test)]
                WORD16_UNPACKS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
                word.unpack_into(source, byte_order, destination);
                Ok(())
            }
            None => self.unpack_generic(source, byte_order, bytes_per_sample, destination),
        }
    }

    /// The generic container loop, one [`read_container`] per sample, which
    /// every Bits Allocated but 16 takes. [`Self::unpack`] checked both
    /// lengths before calling it, and passes the container size it has
    /// already computed.
    fn unpack_generic(
        &self,
        source: &[u8],
        byte_order: ByteOrder,
        bytes_per_sample: usize,
        destination: &mut [Stored],
    ) -> Result<(), PixelError> {
        for (container, output) in source
            .chunks_exact(bytes_per_sample)
            .zip(destination.iter_mut())
        {
            let raw = read_container(container, byte_order)?;
            *output = Stored(self.bits.stored_sample(raw)?);
        }
        Ok(())
    }

    /// The stored samples at indices 0, stride, 2 x stride over one described
    /// frame, PS3.3 C.7.6.3, as an iterator that never allocates.
    ///
    /// The source length is checked against the described frame before the
    /// first container is read, and the returned [`Result`] carries that
    /// check, so an `Ok` iterator reads only containers that exist. A
    /// container or stored-value failure surfaces as an `Err` item at its own
    /// index instead of aborting the iteration, so the caller decides what a
    /// mid-read failure means.
    ///
    /// The caller passes a stride of at least one. The one product call
    /// site, `auto_window_frame`, computes its stride as
    /// `count.div_ceil(AUTO_WINDOW_SAMPLE_CAP)` after refusing a zero count,
    /// so the stride is at least one there, and the reader's own
    /// `debug_assert` guards the contract.
    pub(crate) fn unpack_strided<'a>(
        &self,
        source: &'a [u8],
        byte_order: ByteOrder,
        stride: usize,
    ) -> Result<impl Iterator<Item = Result<Stored, PixelError>> + 'a, PixelError> {
        debug_assert!(stride >= 1, "a stride of zero reads nothing");
        let sample_count = self.sample_count()?;
        let bytes_per_sample = usize::from(self.bits.bits_allocated() / 8);
        let source_length = sample_count
            .checked_mul(bytes_per_sample)
            .ok_or(PixelError::LengthOverflow)?;
        if source.len() != source_length {
            return Err(PixelError::SourceLength);
        }
        // The description is `Copy`, so the iterator owns its bits and the
        // returned type carries only the source's lifetime.
        let description = *self;
        Ok((0..sample_count).step_by(stride).map(move |index| {
            let at = index * bytes_per_sample;
            let container = source
                .get(at..at + bytes_per_sample)
                .ok_or(PixelError::SourceLength)?;
            let raw = read_container(container, byte_order)?;
            Ok(Stored(description.bits.stored_sample(raw)?))
        }))
    }
}

pub(crate) fn read_container(container: &[u8], byte_order: ByteOrder) -> Result<u32, PixelError> {
    match (container, byte_order) {
        ([a], _) => Ok(u32::from(*a)),
        ([a, b], ByteOrder::LittleEndian) => Ok(u32::from(u16::from_le_bytes([*a, *b]))),
        ([a, b], ByteOrder::BigEndian) => Ok(u32::from(u16::from_be_bytes([*a, *b]))),
        ([a, b, c, d], ByteOrder::LittleEndian) => Ok(u32::from_le_bytes([*a, *b, *c, *d])),
        ([a, b, c, d], ByteOrder::BigEndian) => Ok(u32::from_be_bytes([*a, *b, *c, *d])),
        _ => Err(PixelError::SourceLength),
    }
}

fn unsigned_to_f32(value: u32) -> f32 {
    let [a, b, c, d] = value.to_le_bytes();
    let low = u16::from_le_bytes([a, b]);
    let high = u16::from_le_bytes([c, d]);
    f32::from(high) * 65_536.0 + f32::from(low)
}

fn signed_to_f32(value: i64) -> Result<f32, PixelError> {
    if value < 0 {
        let magnitude =
            u32::try_from(value.unsigned_abs()).map_err(|_| PixelError::InvalidBitsStored)?;
        Ok(-unsigned_to_f32(magnitude))
    } else {
        let magnitude = u32::try_from(value).map_err(|_| PixelError::InvalidBitsStored)?;
        Ok(unsigned_to_f32(magnitude))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ByteOrder, PhotometricInterpretation, PixelRepresentation, PlanarConfiguration,
        SampleLayout, StoredBits, StoredPixelDescription, WORD16_UNPACKS,
    };
    use crate::{ImageDimensions, PixelError};
    use ocelli_core::Stored;

    /// A strided read's value as bits, the house `require_ok` pattern: the
    /// read of a described container is asserted, never unwrapped.
    fn sample_bits(sample: Result<Stored, PixelError>) -> u32 {
        assert!(sample.is_ok());
        let Ok(Stored(value)) = sample else { return 0 };
        value.to_bits()
    }

    #[test]
    fn malformed_bit_fields_and_layout_are_refused() {
        let mono = PhotometricInterpretation::Monochrome2;
        assert_eq!(
            StoredBits::new(12, 12, 11, PixelRepresentation::Unsigned),
            Err(PixelError::UnsupportedBitsAllocated)
        );
        assert_eq!(
            StoredBits::new(16, 17, 16, PixelRepresentation::Unsigned),
            Err(PixelError::InvalidBitsStored)
        );
        assert_eq!(
            StoredBits::new(16, 12, 15, PixelRepresentation::Unsigned),
            Err(PixelError::InvalidHighBit)
        );
        assert_eq!(
            SampleLayout::new(3, mono, Some(PlanarConfiguration::Interleaved)),
            Err(PixelError::InvalidSamplesPerPixel)
        );
        assert_eq!(
            SampleLayout::new(1, mono, Some(PlanarConfiguration::Planar)),
            Err(PixelError::InvalidPlanarConfiguration)
        );
        assert_eq!(
            SampleLayout::new(
                3,
                PhotometricInterpretation::YbrFull422,
                Some(PlanarConfiguration::Planar)
            ),
            Err(PixelError::InvalidPlanarConfiguration)
        );
    }

    #[test]
    fn wrong_lengths_are_refused_before_output_mutation() {
        let dimensions = ImageDimensions::new(1, 1);
        let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None);
        let bits = StoredBits::new(16, 12, 11, PixelRepresentation::Signed);
        assert!(dimensions.is_ok());
        assert!(layout.is_ok());
        assert!(bits.is_ok());
        let Ok(dimensions) = dimensions else { return };
        let Ok(layout) = layout else { return };
        let Ok(bits) = bits else { return };
        let description = StoredPixelDescription::new(dimensions, layout, bits);
        let mut output = [Stored(77.0)];
        assert_eq!(
            description.unpack(&[0], ByteOrder::LittleEndian, &mut output),
            Err(PixelError::SourceLength)
        );
        assert_eq!(output[0].0.to_bits(), 77.0_f32.to_bits());
        assert_eq!(
            description.unpack(&[0, 0], ByteOrder::LittleEndian, &mut []),
            Err(PixelError::DestinationLength)
        );
        assert_eq!(output[0].0.to_bits(), 77.0_f32.to_bits());
    }

    #[test]
    fn big_endian_and_thirty_two_bit_containers_are_supported() {
        let dimensions = ImageDimensions::new(1, 1);
        let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None);
        let bits = StoredBits::new(32, 32, 31, PixelRepresentation::Unsigned);
        assert!(dimensions.is_ok());
        assert!(layout.is_ok());
        assert!(bits.is_ok());
        let Ok(dimensions) = dimensions else { return };
        let Ok(layout) = layout else { return };
        let Ok(bits) = bits else { return };
        let description = StoredPixelDescription::new(dimensions, layout, bits);
        let mut output = [Stored(0.0)];
        assert_eq!(
            description.unpack(&[0, 0, 1, 0], ByteOrder::BigEndian, &mut output),
            Ok(())
        );
        assert_eq!(output[0].0.to_bits(), 256.0_f32.to_bits());
    }

    #[test]
    fn every_container_width_and_byte_order_reaches_the_same_stored_value() {
        let dimensions = ImageDimensions::new(1, 1);
        let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome1, None);
        assert!(dimensions.is_ok());
        assert!(layout.is_ok());
        let Ok(dimensions) = dimensions else { return };
        let Ok(layout) = layout else { return };
        assert_eq!(
            layout.photometric_interpretation(),
            PhotometricInterpretation::Monochrome1
        );
        assert_eq!(layout.planar_configuration(), None);

        for (bits, bytes, byte_order) in [
            (8, &[0xff][..], ByteOrder::LittleEndian),
            (16, &[0xff, 0x00][..], ByteOrder::LittleEndian),
            (16, &[0x00, 0xff][..], ByteOrder::BigEndian),
            (32, &[0xff, 0x00, 0x00, 0x00][..], ByteOrder::LittleEndian),
            (32, &[0x00, 0x00, 0x00, 0xff][..], ByteOrder::BigEndian),
        ] {
            let stored_bits = StoredBits::new(bits, bits, bits - 1, PixelRepresentation::Unsigned);
            assert!(stored_bits.is_ok());
            let Ok(stored_bits) = stored_bits else { return };
            let description = StoredPixelDescription::new(dimensions, layout, stored_bits);
            let mut output = [Stored(0.0)];
            assert_eq!(description.unpack(bytes, byte_order, &mut output), Ok(()));
            assert_eq!(output[0].0.to_bits(), 255.0_f32.to_bits());
        }
    }

    /// F-277 AC5, the strided reader's hand-computed fixture.
    ///
    /// PS3.3 C.7.6.3: a sample of Bits Allocated b bits occupies b/8 bytes,
    /// most significant bit first within the word, so a little-endian word
    /// stores its low byte at the lower memory address, and a big-endian
    /// word its high byte there. The reader reads the samples at indices
    /// 0, stride, 2 x stride over one described frame, so sample `k` of the
    /// read sits at byte offset `k * stride * bytes_per_sample`.
    ///
    /// Worked instance, 16-bit little endian, Bits Stored 16, ten samples,
    /// stride 3. The reads are indices 0, 3, 6 and 9, byte offsets 0, 6, 12
    /// and 18. The bytes are `02 01` at 0 to 1, `04 03` at 6 to 7, `06 05`
    /// at 12 to 13 and `08 07` at 18 to 19, every unread container filled
    /// with `EE` to prove it is skipped. Little endian low byte first gives
    /// 0x0102 = 258, 0x0304 = 772, 0x0506 = 1286 and 0x0708 = 1800.
    #[test]
    fn strided_reader_reads_the_hand_computed_samples() {
        let dimensions = ImageDimensions::new(10, 1);
        let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None);
        let bits = StoredBits::new(16, 16, 15, PixelRepresentation::Unsigned);
        assert!(dimensions.is_ok());
        assert!(layout.is_ok());
        assert!(bits.is_ok());
        let Ok(dimensions) = dimensions else { return };
        let Ok(layout) = layout else { return };
        let Ok(bits) = bits else { return };
        let description = StoredPixelDescription::new(dimensions, layout, bits);
        let unread = [0xEE_u8, 0xEE];
        let mut source = Vec::new();
        for index in 0..10 {
            match index {
                0 => source.extend_from_slice(&[0x02, 0x01]),
                3 => source.extend_from_slice(&[0x04, 0x03]),
                6 => source.extend_from_slice(&[0x06, 0x05]),
                9 => source.extend_from_slice(&[0x08, 0x07]),
                _ => source.extend_from_slice(&unread),
            }
        }
        let read = description
            .unpack_strided(&source, ByteOrder::LittleEndian, 3)
            .map(|samples| samples.collect::<Vec<_>>());
        assert!(read.is_ok());
        let Ok(read) = read else { return };
        let bits: Vec<u32> = read.into_iter().map(sample_bits).collect();
        assert_eq!(
            bits,
            vec![
                258.0_f32.to_bits(),
                772.0_f32.to_bits(),
                1286.0_f32.to_bits(),
                1800.0_f32.to_bits(),
            ]
        );

        // The same frame read whole by `unpack` reads every container, so
        // the two routes agree on the samples the stride keeps.
        let mut whole = vec![Stored(0.0); 10];
        assert_eq!(
            description.unpack(&source, ByteOrder::LittleEndian, &mut whole),
            Ok(())
        );
        for (bit, sample) in bits.iter().zip(whole.iter().step_by(3)) {
            assert_eq!(bit, &sample.0.to_bits());
        }
    }

    /// F-277 AC5, the 8-bit and 32-bit containers and the big-endian order
    /// at the stride, with the same index arithmetic worked by hand.
    ///
    /// 8-bit little endian, ten samples, stride 3: one byte per sample, so
    /// indices 0, 3, 6 and 9 are byte offsets 0, 3, 6 and 9, the bytes 10,
    /// 13, 16 and 19.
    ///
    /// 32-bit big endian, six samples, stride 2: four bytes per sample, so
    /// indices 0, 2 and 4 are byte offsets 0, 8 and 16. PS3.3 C.7.6.3 sends
    /// the high byte first, so `00 00 01 00` is 0x00000100 = 256, and the
    /// three reads are 256, 512 and 768.
    #[test]
    fn strided_reader_covers_every_container_width_and_byte_order() {
        let dimensions = ImageDimensions::new(10, 1);
        let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None);
        assert!(dimensions.is_ok());
        assert!(layout.is_ok());
        let Ok(dimensions) = dimensions else { return };
        let Ok(layout) = layout else { return };

        let narrow = StoredBits::new(8, 8, 7, PixelRepresentation::Unsigned);
        assert!(narrow.is_ok());
        let Ok(narrow) = narrow else { return };
        let description = StoredPixelDescription::new(dimensions, layout, narrow);
        let source: Vec<u8> = (10_u8..20).collect();
        let read = description
            .unpack_strided(&source, ByteOrder::LittleEndian, 3)
            .map(|samples| samples.collect::<Vec<_>>());
        assert!(read.is_ok());
        let Ok(read) = read else { return };
        let bits: Vec<u32> = read.into_iter().map(sample_bits).collect();
        assert_eq!(
            bits,
            vec![
                10.0_f32.to_bits(),
                13.0_f32.to_bits(),
                16.0_f32.to_bits(),
                19.0_f32.to_bits(),
            ]
        );

        let wide = StoredBits::new(32, 32, 31, PixelRepresentation::Unsigned);
        assert!(wide.is_ok());
        let Ok(wide) = wide else { return };
        let wide_dimensions = ImageDimensions::new(6, 1);
        assert!(wide_dimensions.is_ok());
        let Ok(wide_dimensions) = wide_dimensions else {
            return;
        };
        let description = StoredPixelDescription::new(wide_dimensions, layout, wide);
        let unread = [0xEE_u8, 0xEE, 0xEE, 0xEE];
        let mut source = Vec::new();
        for index in 0..6 {
            match index {
                0 => source.extend_from_slice(&[0x00, 0x00, 0x01, 0x00]),
                2 => source.extend_from_slice(&[0x00, 0x00, 0x02, 0x00]),
                4 => source.extend_from_slice(&[0x00, 0x00, 0x03, 0x00]),
                _ => source.extend_from_slice(&unread),
            }
        }
        let read = description
            .unpack_strided(&source, ByteOrder::BigEndian, 2)
            .map(|samples| samples.collect::<Vec<_>>());
        assert!(read.is_ok());
        let Ok(read) = read else { return };
        let bits: Vec<u32> = read.into_iter().map(sample_bits).collect();
        assert_eq!(
            bits,
            vec![
                256.0_f32.to_bits(),
                512.0_f32.to_bits(),
                768.0_f32.to_bits(),
            ]
        );
    }

    /// F-277 AC5, masking and sign extension at the stride.
    ///
    /// PS3.3 C.7.6.3: container bits above Bits Stored do not carry the
    /// sample, and a signed sample is extended from its most significant
    /// stored bit, High Bit. A 12-bit signed sample of all ones, raw
    /// `FF 0F` little endian = 0x0FFF, has its High Bit 11 set, so the
    /// extension subtracts 2^12 and the value is -1. A 12-bit unsigned
    /// sample in a container of `34 F1` little endian = 0xF134 keeps only
    /// the low 12 bits, 0x134 = 308.
    #[test]
    fn strided_reader_masks_and_extends_the_sign_from_the_high_bit() {
        let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None);
        assert!(layout.is_ok());
        let Ok(layout) = layout else { return };

        let signed = StoredBits::new(16, 12, 11, PixelRepresentation::Signed);
        assert!(signed.is_ok());
        let Ok(signed) = signed else { return };
        let signed_dimensions = ImageDimensions::new(2, 1);
        assert!(signed_dimensions.is_ok());
        let Ok(signed_dimensions) = signed_dimensions else {
            return;
        };
        let description = StoredPixelDescription::new(signed_dimensions, layout, signed);
        let read = description
            .unpack_strided(&[0xFF, 0x0F, 0x00, 0x00], ByteOrder::LittleEndian, 1)
            .map(|samples| samples.collect::<Vec<_>>());
        assert!(read.is_ok());
        let Ok(read) = read else { return };
        let bits: Vec<u32> = read.into_iter().map(sample_bits).collect();
        assert_eq!(bits, vec![(-1.0_f32).to_bits(), 0.0_f32.to_bits()]);

        let unsigned = StoredBits::new(16, 12, 11, PixelRepresentation::Unsigned);
        assert!(unsigned.is_ok());
        let Ok(unsigned) = unsigned else { return };
        let unsigned_dimensions = ImageDimensions::new(1, 1);
        assert!(unsigned_dimensions.is_ok());
        let Ok(unsigned_dimensions) = unsigned_dimensions else {
            return;
        };
        let description = StoredPixelDescription::new(unsigned_dimensions, layout, unsigned);
        let read = description
            .unpack_strided(&[0x34, 0xF1], ByteOrder::LittleEndian, 1)
            .map(|samples| samples.collect::<Vec<_>>());
        assert!(read.is_ok());
        let Ok(read) = read else { return };
        let bits: Vec<u32> = read.into_iter().map(sample_bits).collect();
        assert_eq!(bits, vec![308.0_f32.to_bits()]);
    }

    /// F-277 AC6, the reader-level refusal. A source that is not the one
    /// described frame, short or long, refuses before any container is read,
    /// the `wrong_lengths_are_refused_before_output_mutation` pattern: the
    /// `Result` carries the length check, so an `Err` means no read ran and
    /// no iterator exists.
    #[test]
    fn strided_reader_refuses_a_wrong_length_before_any_read() {
        let dimensions = ImageDimensions::new(2, 1);
        let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None);
        let bits = StoredBits::new(16, 16, 15, PixelRepresentation::Unsigned);
        assert!(dimensions.is_ok());
        assert!(layout.is_ok());
        assert!(bits.is_ok());
        let Ok(dimensions) = dimensions else { return };
        let Ok(layout) = layout else { return };
        let Ok(bits) = bits else { return };
        let description = StoredPixelDescription::new(dimensions, layout, bits);
        // Two 16-bit samples need four bytes. One byte and five bytes are
        // both refused, and neither yields an iterator.
        assert!(matches!(
            description.unpack_strided(&[0x00], ByteOrder::LittleEndian, 1),
            Err(PixelError::SourceLength)
        ));
        assert!(matches!(
            description.unpack_strided(&[0x00; 5], ByteOrder::LittleEndian, 1),
            Err(PixelError::SourceLength)
        ));
    }

    /// The 16-bit word loop's exhaustive equivalence proof: every container
    /// value from 0 to 65,535, every Bits Stored from 1 to 16 with its one
    /// valid High Bit, both pixel representations and both byte orders.
    /// 4,194,304 cases, each compared with the generic path by `to_bits`.
    ///
    /// Every case carries container bits above Bits Stored, so a mask that
    /// keeps one too many or one too few fails, and every Bits Stored has
    /// containers with the sign bit set and cleared, so an off-by-one in the
    /// sign extension fails.
    #[test]
    fn every_sixteen_bit_container_unpacks_identically() {
        let dimensions = ImageDimensions::new(1, 1);
        let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None);
        assert!(dimensions.is_ok());
        assert!(layout.is_ok());
        let Ok(dimensions) = dimensions else { return };
        let Ok(layout) = layout else { return };
        let mut cases = 0_u32;
        for bits_stored in 1..=16_u8 {
            for representation in [PixelRepresentation::Unsigned, PixelRepresentation::Signed] {
                let bits = StoredBits::new(16, bits_stored, bits_stored - 1, representation);
                assert!(bits.is_ok());
                let Ok(bits) = bits else { return };
                assert!(
                    bits.word16().is_some(),
                    "a 16-bit container reads word by word"
                );
                let description = StoredPixelDescription::new(dimensions, layout, bits);
                for container in 0..=u16::MAX {
                    for byte_order in [ByteOrder::LittleEndian, ByteOrder::BigEndian] {
                        let source = match byte_order {
                            ByteOrder::LittleEndian => container.to_le_bytes(),
                            ByteOrder::BigEndian => container.to_be_bytes(),
                        };
                        let mut fast = [Stored(0.0)];
                        let mut generic = [Stored(0.0)];
                        assert_eq!(description.unpack(&source, byte_order, &mut fast), Ok(()));
                        assert_eq!(
                            description.unpack_generic(&source, byte_order, 2, &mut generic),
                            Ok(())
                        );
                        assert_eq!(
                            fast.first().map(|value| value.0.to_bits()),
                            generic.first().map(|value| value.0.to_bits()),
                            "Bits Stored {bits_stored}, {representation:?}, {byte_order:?}, \
                             container {container:#06x}"
                        );
                        cases += 1;
                    }
                }
            }
        }
        assert_eq!(cases, 65_536 * 16 * 2 * 2);
    }

    /// The 16-bit word loop over whole frames: for every Bits Stored, both
    /// pixel representations and both byte orders, one 512 by 512 frame of
    /// pseudorandom containers. 64 frames and 16,777,216 samples, each
    /// compared with the generic path by `to_bits`.
    #[test]
    fn every_sixteen_bit_shape_unpacks_a_whole_frame_identically() {
        const SIDE: u32 = 512;
        let dimensions = ImageDimensions::new(SIDE, SIDE);
        let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None);
        assert!(dimensions.is_ok());
        assert!(layout.is_ok());
        let Ok(dimensions) = dimensions else { return };
        let Ok(layout) = layout else { return };
        let Ok(side) = usize::try_from(SIDE) else {
            return;
        };
        let Some(samples) = side.checked_mul(side) else {
            return;
        };

        // xorshift64, so the frame is the same on every run and every
        // container bit is exercised without a dependency.
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut containers = Vec::with_capacity(samples);
        for _ in 0..samples {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let Ok(word) = u16::try_from(state & u64::from(u16::MAX)) else {
                return;
            };
            containers.push(word);
        }
        let little: Vec<u8> = containers
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect();
        let big: Vec<u8> = containers
            .iter()
            .flat_map(|word| word.to_be_bytes())
            .collect();

        for bits_stored in 1..=16_u8 {
            for representation in [PixelRepresentation::Unsigned, PixelRepresentation::Signed] {
                let bits = StoredBits::new(16, bits_stored, bits_stored - 1, representation);
                assert!(bits.is_ok());
                let Ok(bits) = bits else { return };
                let description = StoredPixelDescription::new(dimensions, layout, bits);
                for (byte_order, source) in [
                    (ByteOrder::LittleEndian, little.as_slice()),
                    (ByteOrder::BigEndian, big.as_slice()),
                ] {
                    let mut fast = vec![Stored(0.0); samples];
                    let mut generic = vec![Stored(0.0); samples];
                    assert_eq!(description.unpack(source, byte_order, &mut fast), Ok(()));
                    assert_eq!(
                        description.unpack_generic(source, byte_order, 2, &mut generic),
                        Ok(())
                    );
                    for (index, (fast_value, generic_value)) in
                        fast.iter().zip(generic.iter()).enumerate()
                    {
                        assert_eq!(
                            fast_value.0.to_bits(),
                            generic_value.0.to_bits(),
                            "sample {index}, Bits Stored {bits_stored}, {representation:?}, \
                             {byte_order:?}"
                        );
                    }
                }
            }
        }
    }

    /// Only a 16-bit container takes the word loop. The 8-bit and 32-bit
    /// containers keep the generic path, which the per-width cases above
    /// already read through `unpack`.
    #[test]
    fn only_sixteen_bit_containers_read_word_by_word() {
        for (allocated, stored, high) in [(8, 8, 7), (16, 16, 15), (16, 12, 11), (32, 32, 31)] {
            let bits = StoredBits::new(allocated, stored, high, PixelRepresentation::Unsigned);
            assert!(bits.is_ok());
            let Ok(bits) = bits else { return };
            assert_eq!(
                bits.word16().is_some(),
                allocated == 16,
                "Bits Allocated {allocated} takes the word loop only when it is 16"
            );
        }
    }

    /// The 16-bit dispatch is entered, not only equivalent. A test-only
    /// counter records every `unpack` call that takes the word loop, so a
    /// guard forced false fails here by name while the equivalence proofs
    /// above would still pass with both sides on the generic path.
    #[test]
    fn the_sixteen_bit_container_enters_the_word_loop() {
        let dimensions = ImageDimensions::new(1, 2);
        let layout = SampleLayout::new(1, PhotometricInterpretation::Monochrome2, None);
        assert!(dimensions.is_ok());
        assert!(layout.is_ok());
        let Ok(dimensions) = dimensions else { return };
        let Ok(layout) = layout else { return };
        let bits = StoredBits::new(16, 16, 15, PixelRepresentation::Unsigned);
        assert!(bits.is_ok());
        let Ok(bits) = bits else { return };
        assert!(
            bits.word16().is_some(),
            "Bits Allocated 16 is the word-loop shape"
        );
        let description = StoredPixelDescription::new(dimensions, layout, bits);
        let source = [0x34_u8, 0x12, 0x78, 0x56];
        let before = WORD16_UNPACKS.load(core::sync::atomic::Ordering::Relaxed);
        let mut destination = [Stored(0.0), Stored(0.0)];
        assert_eq!(
            description.unpack(&source, ByteOrder::LittleEndian, &mut destination),
            Ok(())
        );
        assert_eq!(
            destination.map(|value| value.0.to_bits()),
            [
                f32::from(0x1234_u16).to_bits(),
                f32::from(0x5678_u16).to_bits()
            ]
        );
        assert!(
            WORD16_UNPACKS.load(core::sync::atomic::Ordering::Relaxed) > before,
            "a 16-bit container must enter the word loop, not the generic one"
        );
    }
}
