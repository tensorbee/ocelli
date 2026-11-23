//! Refusals for malformed image-plane and pixel evidence.

/// A malformed descriptor or a caller-provided buffer of the wrong size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelError {
    /// Image Position Patient contains a non-finite component.
    InvalidImagePosition,
    /// Direction cosines are non-finite, non-unit or not mutually orthogonal.
    InvalidImageOrientation,
    /// Spacing is non-finite, negative, or zero without a matching singleton dimension.
    InvalidPixelSpacing,
    /// Rows or Columns is zero.
    InvalidDimensions,
    /// Bits Allocated is not an 8, 16 or 32-bit container.
    UnsupportedBitsAllocated,
    /// Bits Stored is zero or exceeds Bits Allocated.
    InvalidBitsStored,
    /// High Bit is not Bits Stored minus one.
    InvalidHighBit,
    /// Samples per Pixel does not agree with Photometric Interpretation.
    InvalidSamplesPerPixel,
    /// Planar Configuration is absent or present where the pixel layout forbids it.
    InvalidPlanarConfiguration,
    /// Computing a frame byte or sample count overflowed `usize`.
    LengthOverflow,
    /// The source byte slice is not exactly one described frame.
    SourceLength,
    /// The destination slice is not exactly one described frame.
    DestinationLength,
    /// LUT Descriptor entry count and LUT Data length disagree.
    InvalidLutLength,
    /// LUT Descriptor bits per entry is not 8 or 16.
    InvalidLutBits,
    /// LUT Descriptor first mapped input is outside the 16-bit DICOM range.
    InvalidLutFirstInput,
    /// LUT Data contains a non-finite value.
    NonFiniteLutValue,
    /// LUT Data contains a fractional value.
    NonIntegerLutValue,
    /// LUT Data contains a value outside the unsigned range declared by the descriptor.
    LutValueOutOfRange,
    /// A rescale path is missing either slope or intercept.
    MissingRescale,
    /// Rescale slope or intercept is non-finite.
    InvalidRescale,
    /// Window Center and Window Width have different multiplicities or are empty.
    MismatchedWindowMultiplicity,
    /// The selected window pair does not exist.
    WindowIndexOutOfRange,
    /// The selected centre is non-finite or its width violates the function rule.
    InvalidWindow,
    /// The requested display range is non-finite or descends.
    InvalidDisplayRange,
    /// The presentation stage was asked for a non-greyscale photometric interpretation.
    PresentationLutNotApplicable,
    /// A Presentation LUT Sequence is present and this build does not execute one.
    PresentationLutSequenceUnsupported,
    /// The colour stage was asked for a monochrome frame, whose route is stage 3.
    ColorTransformNotApplicable,
    /// `YBR_ICT` or `YBR_RCT` reached the colour stage untouched by its codec.
    CodecOwnedColorTransform,
    /// A `PALETTE COLOR` frame arrived without its three lookup tables.
    MissingPaletteLut,
    /// Palette lookup tables arrived for a photometric interpretation that has no index.
    UnexpectedPaletteLut,
    /// The three palette channels disagree on entry count or first mapped input.
    MismatchedPaletteDescriptors,
    /// A 4:2:2 chroma pair would be split by an odd Columns or an odd pixel count.
    SubsampledChromaAlignment,
    /// A colour sample or palette entry depth is outside 8 to 16 bits, F-239.
    UnsupportedColourDepth,
    /// A sample display scale was asked of a palette frame, whose stored value is an index.
    SampleScaleNotApplicable,
    /// A video frame was asked of the stored-sample route, or the video
    /// planes were asked of a transform that is not the 4:2:0 video space.
    /// The three decoded planes of `VideoPlanes` are the route, PS3.5 8.2.
    VideoPlanesRequired,
    /// A stream's colour description was attached to a transform that is not
    /// the 4:2:0 video space.
    VideoColourNotApplicable,
    /// The stream signalled a matrix this build does not convert, F-241 item
    /// 6. The `matrix_coefficients` value is carried so the caller's refusal
    /// sentence can name it.
    UnsupportedMatrixCoefficients(u16),
    /// The frame's Bits Stored disagrees with the decoded planes' depth, so
    /// the frame would be converted at one depth and shifted by the other.
    /// The stream's own bit depth is authoritative, PS3.5 8.2.8.
    VideoDepthMismatch,
    /// A caller-owned pixel workspace could not reserve its required capacity.
    AllocationRefused,
}
