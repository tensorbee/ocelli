//! Display-keyed presets and a stored-keyed palette texture, F-044.
//!
//! The preset bytes are the two tables named by the design plan. Palette
//! texels are [`ColorTransform::map_into`], which is [`PaletteColorLut`]'s
//! lookup, copied once. There is no second palette formula.
//!
//! A preset is indexed by the display value `lut_chain` already produced.
//! The index clamp is a property of the table address. It is not applied to
//! the value [`LutChain`] returns. A palette is indexed by the stored sample,
//! per deviation D-23, and the shader does not walk the descriptor.

use bytemuck::{Pod, Zeroable};
use ocelli_core::{Display, Stored, exact_f32_integer};
use ocelli_pixel::{
    ColorTransform, DecodedLayout, DecodedPhotometric, LutChain, MaskDisplay, PaletteColorLut,
    PhotometricInterpretation, PixelDataEncoding, PlanarConfiguration, Rgb, SampleLayout,
    VoiFunction, encode_srgb,
};
use ocelli_viewport::presentation::Colormap;

/// Whether the frame carries an ICC profile, F-240.
///
/// The viewer part states it from the frame it opened and passes it beside
/// the photometric interpretation. A profile the F-240 subset refused keeps
/// the CPU route's own bytes on the GPU tiers too, deviation D-30, so
/// refused and absent bake the same values an unprofiled frame would. A
/// profile the subset accepted cannot be applied by a GPU route, which
/// reports unavailable rather than drawing device RGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IccProfilePresence {
    /// No profile, or one the F-240 subset refused.
    Absent,
    /// A profile the F-240 subset accepted.
    Accepted,
}

/// `grey` or `stops`. No clinical name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetId {
    /// Display value `d` in `0..255` maps to RGB `(d, d, d)`.
    Grey,
    /// Texels `(0, 0, 0)`, `(255, 0, 0)` and `(255, 255, 255)` at 0, 128 and 255.
    ///
    /// Every other index is black.
    Stops,
}

pub(crate) const RAY_COLOUR_BYTES: usize = 16 + 256 * 4;

/// Display colour for a volume ray. Opacity has its own transfer table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VolumeRayColour {
    /// Continuous grayscale through the existing VOI normalization.
    #[default]
    Grayscale,
    /// The existing RGB Stops preset indexed after VOI.
    Stops,
}

impl VolumeRayColour {
    pub(crate) fn uniform_bytes(self) -> Result<&'static [u8; RAY_COLOUR_BYTES], ColourLutError> {
        static GRAYSCALE: [u8; RAY_COLOUR_BYTES] = [0; RAY_COLOUR_BYTES];
        static STOPS: std::sync::LazyLock<Result<[u8; RAY_COLOUR_BYTES], ColourLutError>> =
            std::sync::LazyLock::new(|| {
                let lut =
                    ColourLut::preset(PresetId::Stops, PhotometricInterpretation::Monochrome2)?;
                let mut bytes = [0; RAY_COLOUR_BYTES];
                let (header, words) = bytes.split_at_mut(16);
                let mode = header.get_mut(..4).ok_or(ColourLutError::Length)?;
                mode.copy_from_slice(&1_u32.to_le_bytes());
                if words.len() != lut.texture_bytes().len() {
                    return Err(ColourLutError::Length);
                }
                words.copy_from_slice(lut.texture_bytes());
                Ok(bytes)
            });
        match self {
            Self::Grayscale => Ok(&GRAYSCALE),
            Self::Stops => STOPS.as_ref().map_err(|error| *error),
        }
    }
}

/// Why a colour table was not built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ColourLutError {
    /// ICC, a palette on a monochrome frame, a preset on a palette image,
    /// or a palette channel that does not fit an 8-bit texel.
    ///
    /// The value is not passed through as device RGB.
    #[error("the colour LUT is unavailable")]
    Unavailable,
    /// The destination does not have one RGB triple per stored sample.
    #[error("colour destination length does not match the stored samples")]
    Length,
}

/// Shader `colour.mode`. Zero is the greyscale path.
const MODE_PRESET: u32 = 1;
const MODE_PALETTE: u32 = 2;

/// The uniform beside section 18.4. It does not replace those thirty-two bytes.
///
/// `mode` 0 leaves the greyscale normalisation. `mode` 1 indexes a preset by
/// the display value. `mode` 2 indexes a palette by the stored sample.
/// `origin` is the stored value of palette texel 0. Presets use 0.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
pub(crate) struct ColourParams {
    pub mode: u32,
    pub origin: i32,
    pub last: u32,
    pub pad: u32,
}

impl ColourParams {
    pub(crate) const NONE: Self = Self {
        mode: 0,
        origin: 0,
        last: 0,
        pad: 0,
    };

    pub(crate) fn from_lut(lut: &ColourLut) -> Self {
        // `pad` 1 marks the grey identity table. The fragment shader then
        // uses the 1024 ramp for LINEAR and LINEAR_EXACT. Stops and palette
        // stay on `table_index`.
        let grey = u32::from(lut.preset_id() == Some(PresetId::Grey));
        Self {
            mode: lut.mode(),
            origin: lut.origin(),
            last: lut.last_index(),
            pad: grey,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ColourKind {
    Preset { id: PresetId, bytes: Vec<u8> },
    Palette { bytes: Vec<u8>, origin: i32 },
}

/// A resolved colour table. Either a preset or a palette, never both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColourLut {
    kind: ColourKind,
}

impl ColourLut {
    /// Build a preset table.
    ///
    /// # Errors
    ///
    /// [`ColourLutError::Unavailable`] when the frame is palette colour.
    /// A preset is indexed by a display value, and a palette image has none.
    pub fn preset(
        id: PresetId,
        photometric: PhotometricInterpretation,
    ) -> Result<Self, ColourLutError> {
        if photometric == PhotometricInterpretation::PaletteColor {
            return Err(ColourLutError::Unavailable);
        }
        Ok(Self {
            kind: ColourKind::Preset {
                id,
                bytes: preset_bytes(id),
            },
        })
    }

    /// Bake palette texels with [`ColorTransform::map_into`].
    ///
    /// Texel `i` is the lookup of stored value `origin + i`. `origin` is the
    /// first mapped input and the last texel is the last entry. The table
    /// does not extend to stored 0. The shader subtracts `origin` and clamps
    /// an index outside the table onto an endpoint.
    ///
    /// # Errors
    ///
    /// [`ColourLutError::Unavailable`] when the frame carries an accepted
    /// ICC profile, `icc` being [`IccProfilePresence::Accepted`]: no GPU
    /// route can apply a profile, and baking device RGB beside it would draw
    /// a frame the profile does not describe. A profile the subset refused
    /// is [`IccProfilePresence::Absent`] and bakes the CPU route's own
    /// bytes, deviation D-30. Also [`ColourLutError::Unavailable`] when
    /// [`ColorTransform::resolve`] refuses the photometric interpretation,
    /// which includes both monochrome values, or when a channel is not an
    /// integer in `0..=255`. The entries arrive through
    /// [`PaletteColorLut`]'s display scale, F-239 item 11, the same lookup
    /// tier C reads, so every texel is the value tier C draws and the
    /// refusal is a guard rather than a route.
    pub fn palette(
        lut: PaletteColorLut,
        photometric: PhotometricInterpretation,
        icc: IccProfilePresence,
    ) -> Result<Self, ColourLutError> {
        if icc == IccProfilePresence::Accepted {
            return Err(ColourLutError::Unavailable);
        }
        let (origin, end) = address_span(&lut)?;
        let transform = resolve_palette(lut, photometric)?;
        let bytes = bake(&transform, origin, end)?;
        Ok(Self {
            kind: ColourKind::Palette { bytes, origin },
        })
    }

    /// ICC is unavailable on the GPU routes, F-240.
    ///
    /// A profiled frame reports [`ColourLutError::Unavailable`] rather than
    /// drawing device RGB, `docs/lld/feature-availability.md`'s declaration.
    /// The CPU route applies the matrix and tone-curve subset through
    /// `ColorTransform::with_icc` in `ocelli-pixel`, and a profile the
    /// subset refused keeps the CPU route's own bytes, deviation D-30.
    ///
    /// # Errors
    ///
    /// Always [`ColourLutError::Unavailable`]. The profile is not returned as
    /// device RGB.
    pub fn icc(_photometric: PhotometricInterpretation) -> Result<Self, ColourLutError> {
        Err(ColourLutError::Unavailable)
    }

    /// The preset id, when this table is one.
    #[must_use]
    pub fn preset_id(&self) -> Option<PresetId> {
        match self.kind {
            ColourKind::Preset { id, .. } => Some(id),
            ColourKind::Palette { .. } => None,
        }
    }

    /// RGBA8 texels, height 1, alpha 255.
    #[must_use]
    pub fn texture_bytes(&self) -> &[u8] {
        match &self.kind {
            ColourKind::Preset { bytes, .. } | ColourKind::Palette { bytes, .. } => bytes,
        }
    }

    pub(crate) fn mode(&self) -> u32 {
        match self.kind {
            ColourKind::Preset { .. } => MODE_PRESET,
            ColourKind::Palette { .. } => MODE_PALETTE,
        }
    }

    pub(crate) fn origin(&self) -> i32 {
        match self.kind {
            ColourKind::Preset { .. } => 0,
            ColourKind::Palette { origin, .. } => origin,
        }
    }

    pub(crate) fn last_index(&self) -> u32 {
        let texels = self.texture_bytes().len() / 4;
        u32::try_from(texels.saturating_sub(1)).unwrap_or(0)
    }

    /// Index this preset after [`LutChain::map_into`].
    ///
    /// The display value is not clamped. Only the table address is. A palette
    /// is [`ColourLutError::Unavailable`] here, because its CPU path is
    /// [`ColorTransform::map_into`].
    ///
    /// # Errors
    ///
    /// [`ColourLutError::Unavailable`] for a palette table.
    /// [`ColourLutError::Length`] when the slices differ in length. Nothing
    /// is written in that case.
    pub fn map_preset_into(
        &self,
        chain: &LutChain,
        stored: &[Stored],
        destination: &mut [Rgb],
    ) -> Result<(), ColourLutError> {
        self.map_preset(chain, stored, destination, linear_byte_ramp(chain))
    }

    /// Same bytes as [`Self::map_preset_into`].
    ///
    /// `ramp` is the draw's one decision from [`linear_byte_ramp`]. A caller
    /// that shades many texels passes that decision in, so the window is not
    /// read again for each texel.
    pub(crate) fn map_preset(
        &self,
        chain: &LutChain,
        stored: &[Stored],
        destination: &mut [Rgb],
        ramp: bool,
    ) -> Result<(), ColourLutError> {
        let bytes = match &self.kind {
            ColourKind::Preset { bytes, .. } => bytes.as_slice(),
            ColourKind::Palette { .. } => return Err(ColourLutError::Unavailable),
        };
        if stored.len() != destination.len() {
            return Err(ColourLutError::Length);
        }
        let last = self.last_index();
        for (sample, output) in stored.iter().copied().zip(destination.iter_mut()) {
            let mut display = [Display(0.0)];
            chain
                .map_into(&[sample], &mut display)
                .map_err(|_| ColourLutError::Length)?;
            let shown = display.first().copied().unwrap_or(Display(0.0));
            let index = preset_index(self, chain, shown.0, last, ramp);
            *output = rgb_at(bytes, index);
        }
        Ok(())
    }
}

/// One preset texel for a display value the chain has already produced.
///
/// # Errors
///
/// [`ColourLutError::Unavailable`] for a palette table.
pub(crate) fn preset_rgb(
    lut: &ColourLut,
    chain: &LutChain,
    display: f32,
    ramp: bool,
) -> Result<Rgb, ColourLutError> {
    let bytes = match &lut.kind {
        ColourKind::Preset { bytes, .. } => bytes.as_slice(),
        ColourKind::Palette { .. } => return Err(ColourLutError::Unavailable),
    };
    let index = preset_index(lut, chain, display, lut.last_index(), ramp);
    Ok(rgb_at(bytes, index))
}

/// A preset table resolved for one draw, F-325.
///
/// [`preset_index`] reads three draw invariants for every pixel: the table's
/// last index, whether the Grey preset's ramp addresses it, and whether a VOI
/// LUT sequence's declared range scales the display value first. Resolving
/// them once leaves the per-pixel step with the address arithmetic and the
/// table's own bytes. Every expression is the one the per-pixel form used, on
/// the same inputs, so the bytes cannot move.
pub(crate) struct PresetAddress<'a> {
    /// The preset's RGBA8 texels.
    bytes: &'a [u8],
    /// The table's last texel index, [`ColourLut::last_index`].
    last: u32,
    /// `Some(inverted)` when the Grey preset's 1024-wide ramp addresses it,
    /// the direction the chain inverts.
    ramp: Option<bool>,
    /// `Some(declared_max)` when a VOI LUT sequence scales the display value
    /// by its declared output range.
    scale: Option<f32>,
}

impl<'a> PresetAddress<'a> {
    /// Resolve one draw's preset address state.
    ///
    /// # Errors
    ///
    /// [`ColourLutError::Unavailable`] for a palette table.
    pub(crate) fn new(
        lut: &'a ColourLut,
        chain: &LutChain,
        ramp: bool,
    ) -> Result<Self, ColourLutError> {
        let bytes = match &lut.kind {
            ColourKind::Preset { bytes, .. } => bytes.as_slice(),
            ColourKind::Palette { .. } => return Err(ColourLutError::Unavailable),
        };
        let ramp = if lut.preset_id() == Some(PresetId::Grey) && ramp {
            Some(chain.inverts())
        } else {
            None
        };
        // [`voi_lut_display_byte_value`]'s own test, read once.
        let scale = match chain.voi().lut() {
            Some(_) => {
                let (_, declared_max) = chain.voi().output_range();
                if declared_max.partial_cmp(&0.0) == Some(core::cmp::Ordering::Greater) {
                    Some(declared_max)
                } else {
                    None
                }
            }
            None => None,
        };
        Ok(Self {
            bytes,
            last: lut.last_index(),
            ramp,
            scale,
        })
    }

    /// One preset texel's RGBA bytes for a display value the chain produced.
    ///
    /// [`preset_rgb`]'s address and the bytes [`rgba_from_rgb` in `cpu`]
    /// writes, read straight from the table's own three bytes. A preset
    /// texel's channels are exact integers in `0..=255`, and that byte sink
    /// rounds an exact integer to itself, so the two forms cannot differ. The
    /// alpha is the opaque byte the sink appends rather than the table's own,
    /// which is the same value for every preset.
    pub(crate) fn rgba(&self, display: f32) -> [u8; 4] {
        let index = match self.ramp {
            Some(inverted) => reference_ramp_index(display, inverted),
            None => {
                let scaled = match self.scale {
                    Some(declared_max) => display * 255.0 / declared_max,
                    None => display,
                };
                display_index(scaled, self.last)
            }
        };
        let start = usize::try_from(index).unwrap_or(0).saturating_mul(4);
        let Some(&[red, green, blue]) = self.bytes.get(start..start.saturating_add(3)) else {
            return [0, 0, 0, 255];
        };
        [red, green, blue, 255]
    }
}

/// Map [`Colormap`] onto the two preset tables and build that table.
///
/// Palette colour stays [`ColourLutError::Unavailable`], because a preset is
/// indexed by a display value and a palette image has none.
///
/// # Errors
///
/// [`ColourLutError::Unavailable`] when `photometric` is palette colour.
pub fn colour_lut_for(
    colormap: Colormap,
    photometric: PhotometricInterpretation,
) -> Result<ColourLut, ColourLutError> {
    let id = match colormap {
        Colormap::Grey => PresetId::Grey,
        Colormap::Stops => PresetId::Stops,
    };
    ColourLut::preset(id, photometric)
}

fn preset_bytes(id: PresetId) -> Vec<u8> {
    let mut bytes = vec![0_u8; 256 * 4];
    for index in 0..256_u16 {
        let rgb = match id {
            PresetId::Grey => {
                let channel = u8::try_from(index).unwrap_or(0);
                [channel, channel, channel]
            }
            PresetId::Stops => {
                if index == 128 {
                    [255, 0, 0]
                } else if index == 255 {
                    [255, 255, 255]
                } else {
                    [0, 0, 0]
                }
            }
        };
        let start = usize::from(index).saturating_mul(4);
        if let Some(slot) = bytes.get_mut(start..start.saturating_add(4)) {
            slot.copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    bytes
}

fn address_span(palette: &PaletteColorLut) -> Result<(i32, i32), ColourLutError> {
    let first = palette.first_mapped_input();
    let count = i32::try_from(palette.entry_count()).map_err(|_| ColourLutError::Unavailable)?;
    let last = first
        .checked_add(count.checked_sub(1).ok_or(ColourLutError::Unavailable)?)
        .ok_or(ColourLutError::Unavailable)?;
    Ok((first, last))
}

fn resolve_palette(
    lut: PaletteColorLut,
    photometric: PhotometricInterpretation,
) -> Result<ColorTransform, ColourLutError> {
    let samples = match photometric {
        PhotometricInterpretation::Monochrome1
        | PhotometricInterpretation::Monochrome2
        | PhotometricInterpretation::PaletteColor => 1,
        PhotometricInterpretation::Rgb
        | PhotometricInterpretation::YbrFull
        | PhotometricInterpretation::YbrFull422
        | PhotometricInterpretation::YbrPartial422
        | PhotometricInterpretation::YbrPartial420
        | PhotometricInterpretation::YbrIct
        | PhotometricInterpretation::YbrRct
        | PhotometricInterpretation::Xyb => 3,
    };
    let planar = if samples == 1 {
        None
    } else {
        Some(PlanarConfiguration::Interleaved)
    };
    let layout =
        SampleLayout::new(samples, photometric, planar).map_err(|_| ColourLutError::Unavailable)?;
    ColorTransform::resolve(
        layout,
        PixelDataEncoding::Native,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        Some(lut),
    )
    .map_err(|_| ColourLutError::Unavailable)
}

fn bake(transform: &ColorTransform, origin: i32, end: i32) -> Result<Vec<u8>, ColourLutError> {
    let span = end.checked_sub(origin).ok_or(ColourLutError::Unavailable)?;
    let width_i = span.checked_add(1).ok_or(ColourLutError::Unavailable)?;
    let width = usize::try_from(width_i).map_err(|_| ColourLutError::Unavailable)?;
    let byte_len = width.checked_mul(4).ok_or(ColourLutError::Unavailable)?;
    let mut bytes = vec![0_u8; byte_len];
    for index in 0..width {
        let offset = i32::try_from(index).map_err(|_| ColourLutError::Unavailable)?;
        let stored = origin
            .checked_add(offset)
            .ok_or(ColourLutError::Unavailable)?;
        let sample = f32_from_i32(stored).ok_or(ColourLutError::Unavailable)?;
        let mut destination = [Rgb::BLACK];
        transform
            .map_into(&[Stored(sample)], &mut destination, 1)
            .map_err(|_| ColourLutError::Unavailable)?;
        let rgb = destination.first().copied().unwrap_or(Rgb::BLACK);
        let channels = [
            byte_from_channel(rgb.r).ok_or(ColourLutError::Unavailable)?,
            byte_from_channel(rgb.g).ok_or(ColourLutError::Unavailable)?,
            byte_from_channel(rgb.b).ok_or(ColourLutError::Unavailable)?,
            255_u8,
        ];
        let start = index.checked_mul(4).ok_or(ColourLutError::Unavailable)?;
        let Some(slot) = bytes.get_mut(start..start.saturating_add(4)) else {
            return Err(ColourLutError::Unavailable);
        };
        slot.copy_from_slice(&channels);
    }
    Ok(bytes)
}

/// Grey `LINEAR` and `LINEAR_EXACT` use the pinned renderer's colour texture.
///
/// cornerstone3D 5.8.2 stores the ramp in a 1024-wide texture. The table
/// samples `i / 1023`, `Uint8ClampedArray` rounds half to even, and the
/// fragment shader reads that texture with NEAREST after `CLAMP_TO_EDGE`.
/// Nearest-byte of the continuous display misses that table by one code on
/// the values the signed-mean bound can see. `SIGMOID` is not this ramp.
/// A VOI LUT sequence is not this ramp. `stops` keeps the 256-entry address.
fn preset_index(lut: &ColourLut, chain: &LutChain, display: f32, last: u32, ramp: bool) -> u32 {
    if lut.preset_id() == Some(PresetId::Grey) && ramp {
        reference_ramp_index(display, chain.inverts())
    } else {
        display_index(voi_lut_display_byte_value(chain, display), last)
    }
}

/// F-300. A VOI LUT Sequence's output in display bytes, by DICOM's declared
/// output range, PS3.3 C.11.2.1.1: the descriptor's third value declares
/// the range `0 ..= 2^bits - 1`, which [`ocelli_pixel::VoiTransform::output_range`]
/// carries, and the byte is `round(v * 255 / (2^bits - 1))`, the operator's
/// answer to F-300's Open question 1. A window chain's range is already the
/// 0 to 255 display range and is returned unchanged.
///
/// The one place a VOI LUT's output is scaled to bytes. `ocelli-pixel`'s
/// `LutChain` is not normalised, because the GPU path and the local route
/// read it too.
///
/// Exactness. Every entry is an integer at most 65,535, and so is the
/// presentation stage's reflection `ymax - v`, so `v * 255` is at most
/// 16,711,425, below 2^24, and is exact in `f32`. The one division then
/// rounds once. An 8-bit item divides by 255 and returns `v` exactly. A
/// 16-bit item's quotient is `v / 257`, which is never a half, because
/// `2v = 257 * (2k + 1)` has an odd right side, and its distance from a
/// half is at least `1 / 514`, far above one `f32` unit below 256, so
/// [`display_index`]'s round half up gives the nearest byte.
fn voi_lut_display_byte_value(chain: &LutChain, display: f32) -> f32 {
    if chain.voi().lut().is_none() {
        return display;
    }
    let (_, declared_max) = chain.voi().output_range();
    if declared_max.partial_cmp(&0.0) != Some(core::cmp::Ordering::Greater) {
        return display;
    }
    display * 255.0 / declared_max
}

pub(crate) fn linear_byte_ramp(chain: &LutChain) -> bool {
    let function = chain.voi().window().map(|(_, _, function)| function);
    let linear = matches!(
        function,
        Some(VoiFunction::Linear | VoiFunction::LinearExact)
    );
    let (ymin, ymax) = chain.voi().output_range();
    // Either sign of zero is zero. The shader uses `==`, which has the same
    // answer. Comparing the stored bits would miss a negative-zero floor.
    let floor_is_zero = (ymin.to_bits() & !0x8000_0000) == 0;
    let ceil_is_byte = ymax.to_bits() == 255.0_f32.to_bits();
    linear && floor_is_zero && ceil_is_byte
}

/// Steps in the 1024-wide ramp [`reference_ramp_index`] addresses.
const RAMP_STEPS: usize = 1024;

/// The divisor the ramp's step is scaled by.
const RAMP_DIVISOR: f32 = 1023.0;

/// `2^23`, so an integral ramp step biased by it lands where an `f32`'s low
/// mantissa bits are the step itself. The bias [`preset_key` in `cpu`] uses,
/// without the key range's offset: a step is never negative.
const RAMP_BIAS: f32 = 8_388_608.0;

/// The `f32` bit pattern of [`RAMP_BIAS`].
const RAMP_BASE_BITS: u32 = 0x4B00_0000;

/// The ramp's 1024 bytes in each direction, computed once.
///
/// [`reference_ramp_index`] maps a display value to a step `k` in
/// `0..1024` and then rounds `k / 1023 * 255` to a byte with
/// `round_half_even`. That rounding depends only on `k` and the direction, so
/// the 2048 possible answers are computed here by the same expressions the
/// per-pixel code used. The lookup returns the identical byte, and the
/// per-pixel step keeps the division and the clamp that choose `k`.
///
/// The table is process wide because it depends on nothing the raster owns,
/// not even the window: `k` already carries the window's answer.
struct RampBytes {
    /// `round_half_even(k / 1023 * 255)` for a rising ramp.
    rising: [u8; RAMP_STEPS],
    /// The same for the inverted ramp, `round_half_even((1 - k / 1023) * 255)`.
    inverted: [u8; RAMP_STEPS],
}

impl RampBytes {
    fn get() -> &'static Self {
        static TABLE: std::sync::LazyLock<RampBytes> = std::sync::LazyLock::new(|| {
            let mut rising = [0_u8; RAMP_STEPS];
            let mut inverted = [0_u8; RAMP_STEPS];
            for (step, (up, down)) in rising.iter_mut().zip(inverted.iter_mut()).enumerate() {
                let bin = f32_from_u32(u32::try_from(step).unwrap_or(0)) / RAMP_DIVISOR;
                *up = ramp_byte(bin);
                *down = ramp_byte(1.0 - bin);
            }
            RampBytes { rising, inverted }
        });
        &TABLE
    }
}

/// The byte [`reference_ramp_index`] stored for one ramp sample.
///
/// `round_half_even` already returned a whole number in 0 to 255. Reading
/// that integer replaces a walk over every byte code.
fn ramp_byte(sample: f32) -> u8 {
    let rounded = round_half_even(sample * 255.0);
    match exact_f32_integer(rounded) {
        Ok(integer) => u8::try_from(integer.magnitude).unwrap_or(0),
        Err(_) => 0,
    }
}

/// Byte stored by the 1024-wide ramp. `inverted` complements the table entry,
/// which is how the reference inverts `MONOCHROME1` without a second formula.
///
/// The address is the step `floor(coord * 1024)` in `0..1024`, biased so its
/// mantissa bits are the step. The byte itself is a lookup in [`RampBytes`],
/// which holds every step's rounding, so this function adds no arithmetic the
/// per-pixel path did not already perform.
fn reference_ramp_index(display: f32, inverted: bool) -> u32 {
    if !display.is_finite() {
        return 0;
    }
    let rising = if inverted { 255.0 - display } else { display };
    if !rising.is_finite() || rising <= 0.0 {
        return if inverted { 255 } else { 0 };
    }
    if rising >= 255.0 {
        return if inverted { 0 } else { 255 };
    }
    let width = 1024.0_f32;
    let half = 0.5 / width;
    let mut coord = rising / 255.0;
    if coord < half {
        coord = half;
    } else if coord > 1.0 - half {
        coord = 1.0 - half;
    }
    // The step is integral, so the bias is exact and its low mantissa bits
    // are the step. `coord` is finite, so the bias cannot leave the range.
    let biased = (coord * width).floor() + RAMP_BIAS;
    let step = usize::try_from(biased.to_bits().wrapping_sub(RAMP_BASE_BITS)).unwrap_or(0);
    let table = RampBytes::get();
    let bytes = if inverted {
        &table.inverted
    } else {
        &table.rising
    };
    u32::from(bytes.get(step).copied().unwrap_or(0))
}

/// Round half to even. `Uint8ClampedArray` uses that rule when the image
/// mapper stores `255 * table`.
fn round_half_even(value: f32) -> f32 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    if value >= 255.0 {
        return 255.0;
    }
    let floor = value.floor();
    let fraction = value - floor;
    if fraction > 0.5 {
        return floor + 1.0;
    }
    if fraction < 0.5 {
        return floor;
    }
    let half = floor * 0.5;
    let even = (half.floor() - half).to_bits() == 0.0_f32.to_bits();
    if even { floor } else { floor + 1.0 }
}

/// The final display bytes of one resolved mask display value, F-247.
///
/// The one quantizer both real consumers share, the native preview route
/// and the CPU raster, resolved once per accepted mask before any pixel
/// loop. A P-Value scales into the chain's own P-value space,
/// `v * 255 / 65535`, PS3.3 C.7.6.11's units, and `display_index` rounds
/// it, then the byte replicates. Linear channels clamp to 0 to 1, the
/// landed IEC 61966-2-1 encode runs, the value scales by 255 and
/// `display_index` rounds it. A mask texel is never colormapped and never
/// user-inverted, because it is a chosen display value and not a file
/// value.
#[must_use]
pub fn mask_display_bytes(display: MaskDisplay) -> [u8; 3] {
    match display {
        MaskDisplay::PValue(raw) => {
            // `display_index` answers in 0 to 255 by construction, so the
            // conversion cannot fail.
            let byte =
                u8::try_from(display_index(f32::from(raw) * 255.0 / 65_535.0, 255)).unwrap_or(0);
            [byte, byte, byte]
        }
        MaskDisplay::LinearRgb(channels) => {
            let channel = |linear: f32| {
                let encoded = encode_srgb(linear.clamp(0.0, 1.0)) * 255.0;
                u8::try_from(display_index(encoded, 255)).unwrap_or(0)
            };
            [
                channel(channels[0]),
                channel(channels[1]),
                channel(channels[2]),
            ]
        }
    }
}

/// Table address. `display` itself is not modified.
///
/// Values at or below 0 use texel 0. Values at or above `last` use texel
/// `last`. A finite value in between uses the NEAREST integer, ties up.
///
/// Rounding rather than truncating is not a preference. The pinned reference
/// quantises its colour table with `Math.floor(value * 255 + 0.5)` and reads
/// it back through an 8-bit texture, so it rounds. Deviation D-11 makes that
/// reference the definition of correct, and truncation darkens every frame by
/// about half a display code on the informative region, which HLD 25.1's
/// signed-mean bound of `0.1` rejects. `table_index` in `graph.rs` adds `0.5`
/// in f32 the same way and then truncates. The tier C channel store does not
/// use this addition. It compares with the exact half, so the float just
/// below a tie stays on the lower byte, and since F-239 it sends an exact tie
/// to the even byte. Adding `0.5` in f32 can carry that float onto the next
/// code. This address rule is unchanged by F-239, because the tier A and B
/// shaders' `table_index` is the same addition.
pub fn display_index(display: f32, last: u32) -> u32 {
    if !display.is_finite() || display <= 0.0 {
        return 0;
    }
    let last_f = f32_from_u32(last);
    if display >= last_f {
        return last;
    }
    let rounded = display + 0.5;
    if rounded >= last_f {
        return last;
    }
    let mut lo = 0_u32;
    let mut hi = last;
    while lo < hi {
        let step = hi - lo;
        if step <= 1 {
            break;
        }
        let mid = lo + step / 2;
        if f32_from_u32(mid) <= rounded {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn f32_from_u32(value: u32) -> f32 {
    let high = u16::try_from(value >> 16).unwrap_or(0);
    let low = u16::try_from(value & 0xffff).unwrap_or(0);
    f32::from(high) * 65_536.0 + f32::from(low)
}

fn f32_from_i32(value: i32) -> Option<f32> {
    if value < 0 {
        let magnitude = u16::try_from(value.unsigned_abs()).ok()?;
        Some(-f32::from(magnitude))
    } else {
        Some(f32_from_u32(u32::try_from(value).ok()?))
    }
}

pub(crate) fn byte_from_channel(value: f32) -> Option<u8> {
    if !(0.0..=255.0).contains(&value) {
        return None;
    }
    let mut candidate = 0_u8;
    loop {
        let delta = (f32::from(candidate) - value).abs();
        if delta.to_bits() == 0_f32.to_bits() {
            return Some(candidate);
        }
        if candidate == 255 {
            return None;
        }
        candidate = candidate.saturating_add(1);
    }
}

fn rgb_at(bytes: &[u8], index: u32) -> Rgb {
    let start = usize::try_from(index).unwrap_or(0).saturating_mul(4);
    let channel = |offset: usize| {
        bytes
            .get(start.saturating_add(offset))
            .copied()
            .unwrap_or(0)
    };
    Rgb {
        r: f32::from(channel(0)),
        g: f32::from(channel(1)),
        b: f32::from(channel(2)),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ray_colour_packets_keep_the_mode_and_existing_stops_byte_order()
    -> Result<(), super::ColourLutError> {
        use super::VolumeRayColour;

        let grey = VolumeRayColour::Grayscale.uniform_bytes()?;
        let stops = VolumeRayColour::Stops.uniform_bytes()?;
        assert_eq!(grey.len(), 1040);
        assert!(grey.iter().all(|&byte| byte == 0));
        let entry = |index: usize| stops.get(16 + index * 4..20 + index * 4);
        assert_eq!(
            stops.get(..16),
            Some([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].as_slice())
        );
        assert_eq!(entry(64), Some([0, 0, 0, 255].as_slice()));
        assert_eq!(entry(128), Some([255, 0, 0, 255].as_slice()));
        assert_eq!(entry(255), Some([255, 255, 255, 255].as_slice()));
        Ok(())
    }

    #[test]
    fn the_colour_shader_keeps_one_lut_chain_and_the_two_keys() {
        let module = crate::graph::tier_b_fragment_module();
        assert_eq!(module.matches("fn lut_chain(").count(), 1);
        assert_eq!(module.matches("fn voi_linear(").count(), 1);
        assert_eq!(module.matches("fn voi_linear_exact(").count(), 1);
        assert_eq!(module.matches("fn voi_sigmoid(").count(), 1);
        assert!(module.contains("colour.mode == 2u"));
        assert!(module.contains("colour.mode == 1u"));
        assert_eq!(module.matches("fn reference_ramp_byte(").count(), 1);
        assert!(module.contains("colour.pad == 1u"));
        assert!(!module.contains("@compute"));
        assert!(!module.contains("var<storage"));
    }

    #[test]
    fn colour_params_stay_sixteen_bytes_beside_the_voi_uniform() {
        assert_eq!(std::mem::size_of::<super::ColourParams>(), 16);
        assert_eq!(super::ColourParams::NONE.pad, 0);
        assert_eq!(super::ColourParams::NONE.mode, 0);
        use ocelli_pixel::PhotometricInterpretation;
        let grey = super::ColourLut::preset(
            super::PresetId::Grey,
            PhotometricInterpretation::Monochrome2,
        );
        let Ok(grey) = grey else {
            unreachable!("grey preset is available");
        };
        assert_eq!(super::ColourParams::from_lut(&grey).pad, 1);
        let stops = super::ColourLut::preset(
            super::PresetId::Stops,
            PhotometricInterpretation::Monochrome2,
        );
        let Ok(stops) = stops else {
            unreachable!("stops preset is available");
        };
        assert_eq!(super::ColourParams::from_lut(&stops).pad, 0);
    }

    #[test]
    fn a_colormap_selects_the_matching_preset() {
        use ocelli_pixel::PhotometricInterpretation;
        use ocelli_viewport::presentation::Colormap;

        let grey = super::colour_lut_for(Colormap::Grey, PhotometricInterpretation::Monochrome2);
        assert!(grey.is_ok());
        let Ok(grey) = grey else {
            unreachable!("asserted immediately above");
        };
        assert_eq!(grey.preset_id(), Some(super::PresetId::Grey));

        let stops = super::colour_lut_for(Colormap::Stops, PhotometricInterpretation::Monochrome2);
        assert!(stops.is_ok());
        let Ok(stops) = stops else {
            unreachable!("asserted immediately above");
        };
        assert_eq!(stops.preset_id(), Some(super::PresetId::Stops));

        let palette =
            super::colour_lut_for(Colormap::Grey, PhotometricInterpretation::PaletteColor);
        assert!(matches!(palette, Err(super::ColourLutError::Unavailable)));
    }

    /// Stored 149, 202, 213 and 224 at LINEAR 40/400.
    ///
    /// The continuous display rounds to 197, 231, 238 and 245. The reference
    /// frame `syntax__explicit_vr_le` stores 198, 232, 239 and 246. Those four
    /// codes are the whole signed-mean failure of that view.
    #[test]
    fn grey_linear_matches_the_reference_1024_ramp() {
        use ocelli_core::Stored;
        use ocelli_pixel::{PhotometricInterpretation, VoiFunction};

        let lut = grey_lut(PhotometricInterpretation::Monochrome2);
        let chain = window_chain(VoiFunction::Linear, PhotometricInterpretation::Monochrome2);
        let stored = [Stored(149.0), Stored(202.0), Stored(213.0), Stored(224.0)];
        let mut destination = [ocelli_pixel::Rgb::BLACK; 4];
        assert!(
            lut.map_preset_into(&chain, &stored, &mut destination)
                .is_ok()
        );
        let bytes = [
            channel_byte(&destination, 0),
            channel_byte(&destination, 1),
            channel_byte(&destination, 2),
            channel_byte(&destination, 3),
        ];
        assert_eq!(bytes, [198, 232, 239, 246]);

        let first = stored.first().copied().unwrap_or(Stored(0.0));
        let nearest = super::display_index(chain.apply(first).0, 255);
        assert_eq!(nearest, 197);
    }

    #[test]
    fn a_negative_zero_floor_still_uses_the_reference_ramp() {
        use ocelli_core::Stored;
        use ocelli_pixel::{
            LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence,
            VoiFunction, VoiTransform,
        };

        let lut = grey_lut(PhotometricInterpretation::Monochrome2);
        let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
        let voi = VoiTransform::new(None, &[40.0], &[400.0], 0, VoiFunction::Linear, -0.0, 255.0);
        let (Ok(modality), Ok(voi)) = (modality, voi) else {
            unreachable!("40/400 with a negative-zero floor is a legal window");
        };
        let chain = LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        );
        let Ok(chain) = chain else {
            unreachable!("the chain accepts this window");
        };
        let mut destination = [ocelli_pixel::Rgb::BLACK; 1];
        assert!(
            lut.map_preset_into(&chain, &[Stored(149.0)], &mut destination)
                .is_ok()
        );
        assert_eq!(channel_byte(&destination, 0), 198);
    }

    #[test]
    fn grey_monochrome1_complements_the_reference_ramp() {
        use ocelli_core::Stored;
        use ocelli_pixel::{PhotometricInterpretation, VoiFunction};

        let lut = grey_lut(PhotometricInterpretation::Monochrome1);
        let chain = window_chain(VoiFunction::Linear, PhotometricInterpretation::Monochrome1);
        assert!(chain.inverts());
        let mut destination = [ocelli_pixel::Rgb::BLACK; 1];
        assert!(
            lut.map_preset_into(&chain, &[Stored(149.0)], &mut destination)
                .is_ok()
        );
        assert_eq!(channel_byte(&destination, 0), 57);
    }

    #[test]
    fn sigmoid_keeps_the_nearest_byte() {
        use ocelli_core::Stored;
        use ocelli_pixel::{PhotometricInterpretation, VoiFunction};

        let lut = grey_lut(PhotometricInterpretation::Monochrome2);
        let chain = window_chain(VoiFunction::Sigmoid, PhotometricInterpretation::Monochrome2);
        let sample = Stored(40.0);
        let mut destination = [ocelli_pixel::Rgb::BLACK; 1];
        assert!(
            lut.map_preset_into(&chain, &[sample], &mut destination)
                .is_ok()
        );
        let nearest = super::display_index(chain.apply(sample).0, 255);
        let byte = u8::try_from(nearest).unwrap_or(0);
        assert_eq!(channel_byte(&destination, 0), byte);
    }

    #[test]
    fn a_sixteen_bit_voi_lut_scales_by_its_declared_range_and_reflects_first() {
        // F-300, PS3.3 C.11.2.1.1 and C.11.6. A 16-bit VOI LUT item, first
        // mapped 0, data [0, 1024, 65535], declares the output range 0 to
        // 2^16 - 1 = 65,535. MONOCHROME2: round(1024 * 255 / 65535) =
        // round(3.984) = 4 and 65535 -> 255. MONOCHROME1 reflects inside
        // the declared range first, PS3.3 C.11.6, 65535 - 1024 = 64511, so
        // round(64511 * 255 / 65535) = round(251.016) = 251, 65535 - 0 ->
        // 255 and 65535 - 65535 -> 0. Scaling before the reflection would
        // reflect about 255 and give the same bytes only for an 8-bit item.
        use ocelli_core::Stored;
        use ocelli_pixel::{
            LutChain, LutDescriptor, ModalityTransform, PhotometricInterpretation,
            PresentationLutEvidence, VoiFunction, VoiTransform,
        };
        for (photometric, expected) in [
            (PhotometricInterpretation::Monochrome2, [0_u8, 4, 255]),
            (PhotometricInterpretation::Monochrome1, [255, 251, 0]),
        ] {
            let item = LutDescriptor::new(3, 0, 16, vec![0.0, 1024.0, 65535.0]);
            let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
            let (Ok(item), Ok(modality)) = (item, modality) else {
                unreachable!("a legal 16-bit item and the identity rescale");
            };
            let voi = VoiTransform::new(Some(item), &[], &[], 0, VoiFunction::Linear, 0.0, 1.0);
            let Ok(voi) = voi else {
                unreachable!("an item is always a stage 2");
            };
            let chain = LutChain::new(modality, voi, photometric, PresentationLutEvidence::Absent);
            let Ok(chain) = chain else {
                unreachable!("a monochrome chain");
            };
            let lut = grey_lut(photometric);
            let mut destination = [ocelli_pixel::Rgb::BLACK; 3];
            assert!(
                lut.map_preset_into(
                    &chain,
                    &[Stored(0.0), Stored(1.0), Stored(2.0)],
                    &mut destination
                )
                .is_ok()
            );
            let bytes = [0, 1, 2].map(|index| channel_byte(&destination, index));
            assert_eq!(bytes, expected, "{photometric:?}");
        }
    }

    /// The pre-table ramp tail, verbatim.
    ///
    /// `reference_ramp_index` now reads a 1024-entry table for the rounding.
    /// This is the expression that filled it, kept so a sweep can prove the
    /// lookup returns the same byte for every display value.
    fn per_pixel_ramp_index(display: f32, inverted: bool) -> u32 {
        use ocelli_core::exact_f32_integer;

        if !display.is_finite() {
            return 0;
        }
        let rising = if inverted { 255.0 - display } else { display };
        if !rising.is_finite() || rising <= 0.0 {
            return if inverted { 255 } else { 0 };
        }
        if rising >= 255.0 {
            return if inverted { 0 } else { 255 };
        }
        let width = 1024.0_f32;
        let half = 0.5 / width;
        let mut coord = rising / 255.0;
        if coord < half {
            coord = half;
        } else if coord > 1.0 - half {
            coord = 1.0 - half;
        }
        let bin = (coord * width).floor() / 1023.0;
        let sample = if inverted { 1.0 - bin } else { bin };
        let rounded = super::round_half_even(sample * 255.0);
        let byte = match exact_f32_integer(rounded) {
            Ok(integer) => u8::try_from(integer.magnitude).unwrap_or(0),
            Err(_) => 0,
        };
        u32::from(byte)
    }

    #[test]
    fn the_ramp_table_holds_every_byte_the_per_pixel_formula_rounded() {
        let mut values = vec![
            0.0_f32,
            -0.0,
            -1.0,
            f32::from_bits(1),
            f32::from_bits(0x7f7f_ffff),
            1.0,
            127.5,
            254.0,
            254.999_98,
            255.0,
            255.5,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::from_bits(0x7fc0_0000),
            f32::from_bits(0xffc0_0000),
        ];
        // Every step boundary and every tenth of a display code between
        // them, so the clamp and the floor are both exercised.
        for step in 0..=1024_u32 {
            let coord = super::f32_from_u32(step) / 1024.0;
            values.push(coord * 255.0);
            values.push(coord * 255.0 + f32::from_bits(1));
        }
        for tenth in 0..=2550_u32 {
            values.push(super::f32_from_u32(tenth) * 0.1);
        }
        for inverted in [false, true] {
            for value in &values {
                assert_eq!(
                    super::reference_ramp_index(*value, inverted),
                    per_pixel_ramp_index(*value, inverted),
                    "{value} inverted {inverted}"
                );
            }
        }
    }

    /// The byte sink's answer for one preset texel, the form
    /// [`super::PresetAddress::rgba`] replaced.
    fn table_rgba(
        lut: &super::ColourLut,
        chain: &ocelli_pixel::LutChain,
        display: f32,
        ramp: bool,
    ) -> [u8; 4] {
        let rgb = super::preset_rgb(lut, chain, display, ramp);
        let Ok(rgb) = rgb else {
            unreachable!("a preset table is always available");
        };
        let channel = |value: f32| {
            let byte = super::byte_from_channel(value);
            assert!(byte.is_some(), "a preset channel is an exact byte: {value}");
            byte.unwrap_or(u8::MAX)
        };
        [channel(rgb.r), channel(rgb.g), channel(rgb.b), 255]
    }

    #[test]
    fn the_resolved_preset_address_keeps_the_table_bytes() {
        use ocelli_pixel::{PhotometricInterpretation, VoiFunction};

        let mut displays = vec![
            -1.0_f32,
            -0.0,
            0.0,
            f32::from_bits(1),
            1.0,
            127.5,
            254.5,
            255.0,
            300.0,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::from_bits(0x7fc0_0000),
        ];
        for tenth in 0..=2560_u32 {
            displays.push(super::f32_from_u32(tenth) * 0.1);
        }
        let window = window_chain(VoiFunction::Linear, PhotometricInterpretation::Monochrome2);
        let exact = window_chain(
            VoiFunction::LinearExact,
            PhotometricInterpretation::Monochrome1,
        );
        // A VOI LUT sequence, whose declared range scales the display value
        // before the address. The 16-bit item declares 0 to 65,535.
        let item = ocelli_pixel::LutDescriptor::new(3, 0, 16, vec![0.0, 1024.0, 65_535.0]);
        let modality = ocelli_pixel::ModalityTransform::new(None, Some(1.0), Some(0.0));
        let (Ok(item), Ok(modality)) = (item, modality) else {
            unreachable!("a legal 16-bit item and the identity rescale");
        };
        let voi =
            ocelli_pixel::VoiTransform::new(Some(item), &[], &[], 0, VoiFunction::Linear, 0.0, 1.0);
        let Ok(voi) = voi else {
            unreachable!("an item is always a stage 2");
        };
        let sequence = ocelli_pixel::LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            ocelli_pixel::PresentationLutEvidence::Absent,
        );
        let Ok(sequence) = sequence else {
            unreachable!("a monochrome chain");
        };
        // An 8-bit item declares 0 to 255, so its scale differs from the
        // 16-bit item's, the small declared range the address must rescale.
        let small = ocelli_pixel::LutDescriptor::new(3, 0, 8, vec![0.0, 100.0, 255.0]);
        let small_modality = ocelli_pixel::ModalityTransform::new(None, Some(1.0), Some(0.0));
        let (Ok(small), Ok(small_modality)) = (small, small_modality) else {
            unreachable!("a legal 8-bit item and the identity rescale");
        };
        let small_voi = ocelli_pixel::VoiTransform::new(
            Some(small),
            &[],
            &[],
            0,
            VoiFunction::Linear,
            0.0,
            1.0,
        );
        let Ok(small_voi) = small_voi else {
            unreachable!("an item is always a stage 2");
        };
        let small_sequence = ocelli_pixel::LutChain::new(
            small_modality,
            small_voi,
            PhotometricInterpretation::Monochrome2,
            ocelli_pixel::PresentationLutEvidence::Absent,
        );
        let Ok(small_sequence) = small_sequence else {
            unreachable!("a monochrome chain");
        };
        for lut_id in [super::PresetId::Grey, super::PresetId::Stops] {
            let lut = super::ColourLut::preset(lut_id, PhotometricInterpretation::Monochrome2);
            let Ok(lut) = lut else {
                unreachable!("both presets are available");
            };
            for chain in [&window, &exact, &sequence, &small_sequence] {
                for ramp in [false, true] {
                    let address = super::PresetAddress::new(&lut, chain, ramp);
                    let Ok(address) = address else {
                        unreachable!("a preset table is always available");
                    };
                    for display in &displays {
                        assert_eq!(
                            address.rgba(*display),
                            table_rgba(&lut, chain, *display, ramp),
                            "{lut_id:?} ramp {ramp} display {display}"
                        );
                    }
                }
            }
        }
    }

    fn grey_lut(photometric: ocelli_pixel::PhotometricInterpretation) -> super::ColourLut {
        let lut = super::ColourLut::preset(super::PresetId::Grey, photometric);
        let Ok(lut) = lut else {
            unreachable!("grey preset is available");
        };
        lut
    }

    fn channel_byte(rgb: &[ocelli_pixel::Rgb], index: usize) -> u8 {
        let value = rgb.get(index).map(|pixel| pixel.r).unwrap_or(0.0);
        super::byte_from_channel(value).unwrap_or(u8::MAX)
    }

    fn window_chain(
        function: ocelli_pixel::VoiFunction,
        photometric: ocelli_pixel::PhotometricInterpretation,
    ) -> ocelli_pixel::LutChain {
        use ocelli_pixel::{LutChain, ModalityTransform, PresentationLutEvidence, VoiTransform};

        let modality = ModalityTransform::new(None, Some(1.0), Some(0.0));
        let voi = VoiTransform::new(None, &[40.0], &[400.0], 0, function, 0.0, 255.0);
        let (Ok(modality), Ok(voi)) = (modality, voi) else {
            unreachable!("40/400 is a legal window");
        };
        let chain = LutChain::new(modality, voi, photometric, PresentationLutEvidence::Absent);
        let Ok(chain) = chain else {
            unreachable!("the chain accepts this window");
        };
        chain
    }
}
