//! Modality and VOI LUT stages from DICOM PS3.3 C.11.

use alloc::vec::Vec;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use glam::Vec2;
use ocelli_core::{Display, Modality, Stored};

/// Clones of [`LutDescriptor`]. Each one copies both owned buffers.
static LUT_DESCRIPTOR_CLONES: AtomicUsize = AtomicUsize::new(0);

/// Source of every [`LutDescriptor`]'s unique identity.
///
/// The counter never wraps in practice, and a value taken from it is never
/// handed out twice, so a freed descriptor's identity cannot be reused by a
/// later one even when its buffers land on the same address. The counter
/// is 64 bits wide, so the crate needs a target with 64-bit atomics, which
/// every target this repository builds has.
static NEXT_LUT_IDENTITY: AtomicU64 = AtomicU64::new(1);

fn next_lut_identity() -> u64 {
    NEXT_LUT_IDENTITY.fetch_add(1, Ordering::Relaxed)
}

/// How many [`LutDescriptor`] values have been cloned.
///
/// A draw that clones a presentation increments this. The raster's own
/// allocation counter cannot see those buffers.
#[must_use]
pub fn lut_descriptor_clones() -> usize {
    LUT_DESCRIPTOR_CLONES.load(Ordering::Relaxed)
}

use crate::{
    PixelError,
    stored_pixel::{ByteOrder, PhotometricInterpretation, StoredBits, read_container},
};

/// Validated LUT Descriptor and its setup-time-owned LUT Data.
#[derive(Debug)]
pub struct LutDescriptor {
    /// A process-wide unique identity, never reused.
    ///
    /// It is not part of value equality. It exists so a cache can name this
    /// descriptor without copying its data and without depending on a buffer
    /// address that the allocator may hand to another descriptor.
    id: u64,
    inputs: Vec<f32>,
    values: Vec<f32>,
    bits_per_entry: u8,
    /// The descriptor's first value as declared. Zero still means 65,536.
    declared_entry_count: u16,
    /// DICOM PS3.3 C.11.2.1.1's declared output range, upper bound.
    ///
    /// Retained from construction rather than re-derived from
    /// `bits_per_entry`, so the mapping from entry size to range exists once,
    /// inside the validation that refuses every other entry size.
    largest_representable_value: f32,
    /// PS3.3 C.7.6.3.1.5's second descriptor value, kept as the `i32` the
    /// caller passed so a later reader does not have to invert the `f32`.
    first_mapped_input: i32,
}

/// Value equality, which deliberately ignores [`LutDescriptor::identity`].
///
/// Two descriptors with the same data and descriptor fields are equal even
/// though their identities differ. The identity names a cache entry, and a
/// clone takes a fresh one so a cache keyed on it treats the clone as a new
/// input and rebuilds rather than serving the original's entries.
impl PartialEq for LutDescriptor {
    fn eq(&self, other: &Self) -> bool {
        self.inputs == other.inputs
            && self.values == other.values
            && self.bits_per_entry == other.bits_per_entry
            && self.declared_entry_count == other.declared_entry_count
            && self.largest_representable_value == other.largest_representable_value
            && self.first_mapped_input == other.first_mapped_input
    }
}

impl Clone for LutDescriptor {
    fn clone(&self) -> Self {
        LUT_DESCRIPTOR_CLONES.fetch_add(1, Ordering::Relaxed);
        Self {
            id: next_lut_identity(),
            inputs: self.inputs.clone(),
            values: self.values.clone(),
            bits_per_entry: self.bits_per_entry,
            declared_entry_count: self.declared_entry_count,
            largest_representable_value: self.largest_representable_value,
            first_mapped_input: self.first_mapped_input,
        }
    }
}

impl LutDescriptor {
    /// Validate the DICOM three-value LUT Descriptor against its LUT Data.
    ///
    /// An entry count of zero means 65,536 entries. The first mapped input is
    /// signed or unsigned because the descriptor's VR follows the input pixel
    /// representation.
    pub fn new(
        entry_count: u16,
        first_mapped_input: i32,
        bits_per_entry: u8,
        values: Vec<f32>,
    ) -> Result<Self, PixelError> {
        let expected = if entry_count == 0 {
            65_536
        } else {
            usize::from(entry_count)
        };
        if values.len() != expected {
            return Err(PixelError::InvalidLutLength);
        }
        if !matches!(bits_per_entry, 8 | 16) {
            return Err(PixelError::InvalidLutBits);
        }
        if !(-32_768..=65_535).contains(&first_mapped_input) {
            return Err(PixelError::InvalidLutFirstInput);
        }
        if !values.iter().all(|value| value.is_finite()) {
            return Err(PixelError::NonFiniteLutValue);
        }
        let largest_value = match bits_per_entry {
            8 => 255.0,
            16 => 65_535.0,
            _ => return Err(PixelError::InvalidLutBits),
        };
        if values
            .iter()
            .any(|value| *value < 0.0 || *value > largest_value)
        {
            return Err(PixelError::LutValueOutOfRange);
        }
        if values.iter().any(|value| *value % 1.0 > 0.0) {
            return Err(PixelError::NonIntegerLutValue);
        }

        let mut inputs = Vec::with_capacity(expected);
        let mut input = descriptor_input_to_f32(first_mapped_input)?;
        for _ in 0..expected {
            inputs.push(input);
            input += 1.0;
        }
        Ok(Self {
            id: next_lut_identity(),
            inputs,
            values,
            bits_per_entry,
            declared_entry_count: entry_count,
            largest_representable_value: largest_value,
            first_mapped_input,
        })
    }

    /// This descriptor's unique identity.
    ///
    /// A process-wide counter assigned it when the descriptor was built, and
    /// no later descriptor, including a clone, ever receives the same value.
    /// A cache can therefore name a LUT without copying its data and without
    /// relying on a buffer address, which the allocator may reuse.
    #[must_use]
    pub const fn identity(&self) -> u64 {
        self.id
    }

    /// Bits per LUT entry from the descriptor.
    pub const fn bits_per_entry(&self) -> u8 {
        self.bits_per_entry
    }

    /// The largest value the descriptor's entry size can represent.
    ///
    /// DICOM PS3.3 C.11.2.1.1 defines a LUT's output range from the
    /// descriptor's third value, so this is the declared range rather than the
    /// largest entry actually present. It is the same bound
    /// [`LutDescriptor::new`] used to refuse out-of-range LUT Data, so the
    /// entry-size-to-range mapping has one definition.
    const fn largest_representable_value(&self) -> f32 {
        self.largest_representable_value
    }

    /// Owned sample storage, excluding this descriptor itself.
    pub(crate) fn heap_bytes(&self) -> usize {
        self.inputs
            .capacity()
            .saturating_add(self.values.capacity())
            .saturating_mul(size_of::<f32>())
    }

    /// Number of entries, which is the descriptor's first value resolved.
    ///
    /// Resolved, so a declared `0` has already become 65,536 here. Palette
    /// colour compares this across its three channels.
    pub fn entry_count(&self) -> usize {
        self.values.len()
    }

    /// The descriptor's first value before the zero-means-65,536 rule.
    ///
    /// DICOM PS3.3 C.11.2.1.1. A later reader uses this rather than inverting
    /// [`Self::entry_count`], which cannot tell a declared zero from 65,536.
    pub const fn declared_entry_count(&self) -> u16 {
        self.declared_entry_count
    }

    /// The LUT Data this descriptor was validated with.
    ///
    /// A read. It does not clone the descriptor, so
    /// [`lut_descriptor_clones`] does not move.
    pub fn values(&self) -> &[f32] {
        &self.values
    }

    /// PS3.3 C.7.6.3.1.5's second value, the first stored pixel value mapped.
    pub const fn first_mapped_input(&self) -> i32 {
        self.first_mapped_input
    }

    /// The first mapped input, as bits so it is comparable.
    ///
    /// Bit equality is value equality for this field, and the two ways it
    /// could fail to be are both unreachable. A NaN cannot get here, because
    /// [`LutDescriptor::new`] builds the value from
    /// [`descriptor_input_to_f32`] over a validated `i32`. Negative zero
    /// cannot either, because that function only negates a magnitude it took
    /// from a value it already knows is below zero, so the magnitude is at
    /// least one.
    pub(crate) fn first_input_bits(&self) -> u32 {
        self.inputs.first().copied().unwrap_or(0.0).to_bits()
    }

    pub(crate) fn lookup_index(&self, input: f32) -> usize {
        let after = self.inputs.partition_point(|candidate| *candidate <= input);
        after.saturating_sub(1).min(self.values.len() - 1)
    }

    pub(crate) fn lookup(&self, input: f32) -> f32 {
        self.values
            .get(self.lookup_index(input))
            .copied()
            .unwrap_or(0.0)
    }
}

fn descriptor_input_to_f32(value: i32) -> Result<f32, PixelError> {
    if value < 0 {
        let magnitude =
            u16::try_from(value.unsigned_abs()).map_err(|_| PixelError::InvalidLutFirstInput)?;
        Ok(-f32::from(magnitude))
    } else {
        let magnitude = u16::try_from(value).map_err(|_| PixelError::InvalidLutFirstInput)?;
        Ok(f32::from(magnitude))
    }
}

/// Apply rescale slope and intercept, PS3.3 C.11.1.
pub fn modality(stored: Stored, slope: f32, intercept: f32) -> Modality {
    Modality(stored.0 * slope + intercept)
}

/// A validated Modality LUT Sequence or rescale selection.
#[derive(Clone, Debug, PartialEq)]
pub struct ModalityTransform(ModalitySelection);

#[derive(Clone, Debug, PartialEq)]
enum ModalitySelection {
    /// Modality LUT Sequence. This takes precedence over rescale.
    Lut(LutDescriptor),
    /// Rescale Slope and Rescale Intercept.
    Rescale {
        /// Rescale Slope.
        slope: f32,
        /// Rescale Intercept.
        intercept: f32,
    },
}

impl ModalityTransform {
    /// Select a sequence when present, otherwise validate slope and intercept.
    pub fn new(
        lut: Option<LutDescriptor>,
        slope: Option<f32>,
        intercept: Option<f32>,
    ) -> Result<Self, PixelError> {
        if let Some(lut) = lut {
            return Ok(Self(ModalitySelection::Lut(lut)));
        }
        let (Some(slope), Some(intercept)) = (slope, intercept) else {
            return Err(PixelError::MissingRescale);
        };
        if !slope.is_finite() || !intercept.is_finite() {
            return Err(PixelError::InvalidRescale);
        }
        Ok(Self(ModalitySelection::Rescale { slope, intercept }))
    }

    /// Map one Stored value to Modality space.
    pub fn apply(&self, stored: Stored) -> Modality {
        match &self.0 {
            ModalitySelection::Lut(lut) => Modality(lut.lookup(stored.0)),
            ModalitySelection::Rescale { slope, intercept } => modality(stored, *slope, *intercept),
        }
    }

    /// HLD section 18.4's `slope` and `intercept`, or `None` for a sequence.
    ///
    /// **An accessor over state this type already holds, adding no
    /// arithmetic.** Section 18 says to implement the chain once here "and let
    /// the shader read the parameters", and this is the reading half. F-041
    /// builds the uniform from it.
    ///
    /// `None` when a Modality LUT Sequence was selected. Section 18's stage
    /// table says a sequence takes precedence over rescale, and section 18.4's
    /// uniform has no field for one, so there is nothing honest to return.
    /// Returning the rescale values a sequence overrode would answer a
    /// different question with numbers that look right.
    pub const fn rescale(&self) -> Option<(f32, f32)> {
        match &self.0 {
            ModalitySelection::Lut(_) => None,
            ModalitySelection::Rescale { slope, intercept } => Some((*slope, *intercept)),
        }
    }

    /// The selected Modality LUT Sequence, or `None` when rescale was selected.
    ///
    /// An accessor over state already held. It does not apply the LUT.
    pub const fn lut(&self) -> Option<&LutDescriptor> {
        match &self.0 {
            ModalitySelection::Lut(lut) => Some(lut),
            ModalitySelection::Rescale { .. } => None,
        }
    }

    /// Map caller-provided slices without allocating.
    pub fn map_into(
        &self,
        source: &[Stored],
        destination: &mut [Modality],
    ) -> Result<(), PixelError> {
        if source.len() != destination.len() {
            return Err(PixelError::DestinationLength);
        }
        for (stored, output) in source.iter().copied().zip(destination.iter_mut()) {
            *output = self.apply(stored);
        }
        Ok(())
    }
}

/// Window function named by VOI LUT Function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiFunction {
    /// PS3.3 C.11.2.1.2, including `c - 0.5` and `w - 1`.
    Linear,
    /// PS3.3 C.11.2.1.3.2.
    LinearExact,
    /// PS3.3 C.11.2.1.3.1.
    Sigmoid,
}

/// A validated VOI LUT Sequence or window selection.
#[derive(Clone, Debug, PartialEq)]
pub struct VoiTransform(VoiSelection);

#[derive(Clone, Debug, PartialEq)]
enum VoiSelection {
    /// VOI LUT Sequence. This takes precedence over window values.
    Lut(LutDescriptor),
    /// One selected centre-width pair and function.
    Window {
        /// Window Center.
        center: f32,
        /// Window Width.
        width: f32,
        /// VOI LUT Function.
        function: VoiFunction,
        /// Minimum output value.
        ymin: f32,
        /// Maximum output value.
        ymax: f32,
    },
}

impl VoiTransform {
    /// Select a sequence when present, otherwise validate one window pair.
    pub fn new(
        lut: Option<LutDescriptor>,
        centers: &[f32],
        widths: &[f32],
        selected: usize,
        function: VoiFunction,
        ymin: f32,
        ymax: f32,
    ) -> Result<Self, PixelError> {
        if let Some(lut) = lut {
            return Ok(Self(VoiSelection::Lut(lut)));
        }
        if centers.is_empty() || centers.len() != widths.len() {
            return Err(PixelError::MismatchedWindowMultiplicity);
        }
        let (Some(center), Some(width)) = (centers.get(selected), widths.get(selected)) else {
            return Err(PixelError::WindowIndexOutOfRange);
        };
        if !ymin.is_finite() || !ymax.is_finite() || ymin > ymax {
            return Err(PixelError::InvalidDisplayRange);
        }
        let width_is_valid = match function {
            VoiFunction::Linear => *width >= 1.0,
            VoiFunction::LinearExact | VoiFunction::Sigmoid => *width > 0.0,
        };
        if !center.is_finite() || !width.is_finite() || !width_is_valid {
            return Err(PixelError::InvalidWindow);
        }
        Ok(Self(VoiSelection::Window {
            center: *center,
            width: *width,
            function,
            ymin,
            ymax,
        }))
    }

    /// Map one Modality value to Display space.
    pub fn apply(&self, modality: Modality) -> Display {
        match &self.0 {
            VoiSelection::Lut(lut) => Display(lut.lookup(modality.0)),
            VoiSelection::Window {
                center,
                width,
                function,
                ymin,
                ymax,
            } => Display(apply_window(
                modality.0, *center, *width, *function, *ymin, *ymax,
            )),
        }
    }

    /// HLD section 18.4's `center`, `width` and `fn_kind`, or `None` for a
    /// sequence.
    ///
    /// The stage 2 half of [`ModalityTransform::rescale`], with the same
    /// reasoning: an accessor over state already held, no arithmetic, and
    /// `None` where the uniform cannot express what was selected. **The window
    /// pair returned is the SELECTED one**, resolved once by
    /// [`VoiTransform::new`] from the possibly multi-valued Window Center and
    /// Window Width of PS3.3 C.11.2.1.1, so a caller reading this cannot
    /// re-select and cannot select differently.
    pub const fn window(&self) -> Option<(f32, f32, VoiFunction)> {
        match &self.0 {
            VoiSelection::Lut(_) => None,
            VoiSelection::Window {
                center,
                width,
                function,
                ..
            } => Some((*center, *width, *function)),
        }
    }

    /// The selected VOI LUT Sequence, or `None` when a window was selected.
    ///
    /// An accessor over state already held. It does not apply the LUT.
    pub const fn lut(&self) -> Option<&LutDescriptor> {
        match &self.0 {
            VoiSelection::Lut(lut) => Some(lut),
            VoiSelection::Window { .. } => None,
        }
    }

    /// The stage's output range, which stage 3's reflection needs.
    ///
    /// A window carries the `[ymin, ymax]` it was validated with. A VOI LUT
    /// Sequence's range is DICOM PS3.3 C.11.2.1.1's `0 ..= 2^bits - 1`, taken
    /// from the descriptor's third value rather than from the largest entry
    /// present, because the descriptor is what declares the range.
    pub fn output_range(&self) -> (f32, f32) {
        match &self.0 {
            VoiSelection::Lut(lut) => (0.0, lut.largest_representable_value()),
            VoiSelection::Window { ymin, ymax, .. } => (*ymin, *ymax),
        }
    }

    /// Map caller-provided slices without allocating.
    pub fn map_into(
        &self,
        source: &[Modality],
        destination: &mut [Display],
    ) -> Result<(), PixelError> {
        if source.len() != destination.len() {
            return Err(PixelError::DestinationLength);
        }
        for (modality, output) in source.iter().copied().zip(destination.iter_mut()) {
            *output = self.apply(modality);
        }
        Ok(())
    }
}

/// DICOM PS3.3 C.11.6 Presentation LUT Shape `(2050,0020)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentationLutShape {
    /// The VOI stage's output is already P-Values.
    Identity,
    /// The VOI stage's output is reflected within its range.
    Inverse,
}

/// Which of PS3.3 C.11.6's three presentation states the data set carries.
///
/// Naming all three keeps "no shape declared" distinguishable from "a shape
/// declared IDENTITY", which is the distinction the resolution rule turns on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentationLutEvidence {
    /// Neither Presentation LUT Shape nor Presentation LUT Sequence is present.
    Absent,
    /// Presentation LUT Shape `(2050,0020)` is present.
    Shape(PresentationLutShape),
    /// Presentation LUT Sequence `(2050,0010)` is present.
    Sequence,
}

/// Stage 3, Display to Display, within one declared output range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresentationTransform {
    shape: PresentationLutShape,
    ymin: f32,
    ymax: f32,
}

impl PresentationTransform {
    /// Resolve the presentation shape from PS3.3 C.11.6 and C.7.6.3.1.2.
    ///
    /// An explicit Presentation LUT Shape decides alone. Photometric
    /// Interpretation supplies the default only when no shape is declared, so
    /// the two can never compose into a second inversion. A `MONOCHROME1`
    /// frame carrying an explicit `IDENTITY` is therefore not inverted, which
    /// is the presentation state being honoured.
    ///
    /// # Errors
    ///
    /// Three refusals, reported in this order, because each is a stronger
    /// statement about why the stage cannot run than the one after it.
    /// [`PixelError::InvalidDisplayRange`] for a non-finite or descending
    /// range. [`PixelError::PresentationLutNotApplicable`] for a colour or
    /// palette photometric interpretation, whose route to RGB is stage 4.
    /// [`PixelError::PresentationLutSequenceUnsupported`] for a declared
    /// Presentation LUT Sequence, because executing one is not implemented and
    /// silently applying a shape instead would answer a different question.
    pub fn new(
        evidence: PresentationLutEvidence,
        photometric: PhotometricInterpretation,
        ymin: f32,
        ymax: f32,
    ) -> Result<Self, PixelError> {
        if !ymin.is_finite() || !ymax.is_finite() || ymin > ymax {
            return Err(PixelError::InvalidDisplayRange);
        }
        let monochrome1 = match photometric {
            PhotometricInterpretation::Monochrome1 => true,
            PhotometricInterpretation::Monochrome2 => false,
            PhotometricInterpretation::PaletteColor
            | PhotometricInterpretation::Rgb
            | PhotometricInterpretation::YbrFull
            | PhotometricInterpretation::YbrFull422
            | PhotometricInterpretation::YbrPartial422
            | PhotometricInterpretation::YbrPartial420
            | PhotometricInterpretation::YbrIct
            | PhotometricInterpretation::YbrRct
            | PhotometricInterpretation::Xyb => {
                return Err(PixelError::PresentationLutNotApplicable);
            }
        };
        let shape = match evidence {
            PresentationLutEvidence::Sequence => {
                return Err(PixelError::PresentationLutSequenceUnsupported);
            }
            PresentationLutEvidence::Shape(shape) => shape,
            PresentationLutEvidence::Absent if monochrome1 => PresentationLutShape::Inverse,
            PresentationLutEvidence::Absent => PresentationLutShape::Identity,
        };
        Ok(Self { shape, ymin, ymax })
    }

    /// INVERSE over `[ymin, ymax]`, with no photometric interpretation.
    ///
    /// Deviation D-29's colour invert is this stage's reflection applied to
    /// each of R, G and B. [`Self::new`] refuses every colour space, which is
    /// D-23's partition and stays true, so the colour window reaches the same
    /// arithmetic through this crate-private door rather than by naming a
    /// monochrome interpretation the frame does not have.
    ///
    /// # Errors
    ///
    /// [`PixelError::InvalidDisplayRange`] for a non-finite or descending range.
    pub(crate) fn inverse_over(ymin: f32, ymax: f32) -> Result<Self, PixelError> {
        if !ymin.is_finite() || !ymax.is_finite() || ymin > ymax {
            return Err(PixelError::InvalidDisplayRange);
        }
        Ok(Self {
            shape: PresentationLutShape::Inverse,
            ymin,
            ymax,
        })
    }

    /// Whether this stage inverts, which is HLD section 18.4's `invert : u32`.
    pub const fn inverts(&self) -> bool {
        matches!(self.shape, PresentationLutShape::Inverse)
    }

    /// Map one Display value through PS3.3 C.11.6.
    pub fn apply(&self, display: Display) -> Display {
        match self.shape {
            // A no-op rather than an arithmetic round trip, so an IDENTITY
            // chain is bit-identical to the VOI stage alone.
            PresentationLutShape::Identity => display,
            // Reflection about the midpoint of the output range. Writing
            // `ymax - y` is correct only when ymin is zero.
            PresentationLutShape::Inverse => Display(self.ymin + self.ymax - display.0),
        }
    }
}

/// DICOM PS3.3 C.11 stages 1 to 3, composed in order and applied once each.
///
/// HLD section 18 requires this arithmetic to exist exactly once. This type
/// composes the existing stage implementations and adds none of its own. Its
/// reason to exist is that inversion has two possible sources and the
/// resolution between them has to happen in one place.
#[derive(Clone, Debug, PartialEq)]
pub struct LutChain {
    modality: ModalityTransform,
    voi: VoiTransform,
    presentation: PresentationTransform,
}

impl LutChain {
    /// Compose stages 1 to 3, resolving the presentation shape once.
    ///
    /// # Errors
    ///
    /// Propagates [`PresentationTransform::new`]'s refusals unchanged.
    pub fn new(
        modality: ModalityTransform,
        voi: VoiTransform,
        photometric: PhotometricInterpretation,
        evidence: PresentationLutEvidence,
    ) -> Result<Self, PixelError> {
        let (ymin, ymax) = voi.output_range();
        let presentation = PresentationTransform::new(evidence, photometric, ymin, ymax)?;
        Ok(Self {
            modality,
            voi,
            presentation,
        })
    }

    /// The single resolved inversion flag HLD section 18.4's uniform carries.
    pub const fn inverts(&self) -> bool {
        self.presentation.inverts()
    }

    /// Stage 1's transform, so a caller can read its parameters.
    ///
    /// Shared, never owned. The chain resolved the composition once and a
    /// caller reading a stage must not be able to rebuild it differently.
    pub const fn modality(&self) -> &ModalityTransform {
        &self.modality
    }

    /// Stage 2's transform, so a caller can read its parameters and its range.
    ///
    /// Section 18.4's `ymin` and `ymax` come from
    /// [`VoiTransform::output_range`] on this, which is the SAME range stage 3
    /// was constructed with by [`LutChain::new`]. That is what stops the
    /// uniform from carrying one range while the resolved inversion was
    /// computed about another.
    pub const fn voi(&self) -> &VoiTransform {
        &self.voi
    }

    /// Map one Stored value through stages 1, 2 and 3 in PS3.3 C.11's order.
    pub fn apply(&self, stored: Stored) -> Display {
        self.presentation
            .apply(self.voi.apply(self.modality.apply(stored)))
    }

    /// Map caller-provided slices without allocating.
    ///
    /// # Errors
    ///
    /// Returns [`PixelError::DestinationLength`] before the first write when
    /// the two slices differ in length.
    pub fn map_into(
        &self,
        source: &[Stored],
        destination: &mut [Display],
    ) -> Result<(), PixelError> {
        if source.len() != destination.len() {
            return Err(PixelError::DestinationLength);
        }
        for (stored, output) in source.iter().copied().zip(destination.iter_mut()) {
            *output = self.apply(stored);
        }
        Ok(())
    }

    /// One display value for every integer stored sample `bits` allows.
    ///
    /// DICOM PS3.3 C.11.2.1.2 and C.11.2.1.3 define the window functions. Each
    /// entry is [`Self::apply`] of that bit pattern, so the table adds no
    /// arithmetic. Returns `None` when Bits Stored exceeds 16, which is more
    /// than 65,536 entries.
    #[must_use]
    pub fn stored_sample_table(&self, bits: StoredBits) -> Option<StoredSampleTable> {
        if bits.bits_stored() > 16 {
            return None;
        }
        let count = 1_usize << usize::from(bits.bits_stored());
        let mut entries = Vec::with_capacity(count);
        for pattern in 0..count {
            let raw = u32::try_from(pattern).ok()?;
            let sample = bits.stored_sample(raw).ok()?;
            entries.push(self.apply(Stored(sample)));
        }
        Some(StoredSampleTable { entries, bits })
    }
}

/// Display values for every integer stored sample a frame can hold.
///
/// Built only by [`LutChain::stored_sample_table`]. The index is the masked
/// stored bit pattern from PS3.3 C.7.6.3.
#[derive(Clone, Debug)]
pub struct StoredSampleTable {
    entries: Vec<Display>,
    bits: StoredBits,
}

impl StoredSampleTable {
    /// Number of patterns, which is `2^BitsStored`.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the table has no patterns. A validated bit width never does.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Display value of each pattern, in pattern order.
    #[must_use]
    pub fn entries(&self) -> &[Display] {
        &self.entries
    }

    /// Display value of one masked pattern.
    #[must_use]
    pub fn get(&self, pattern: u32) -> Option<Display> {
        let index = usize::try_from(pattern).ok()?;
        self.entries.get(index).copied()
    }

    /// Bit fields this table was built for.
    #[must_use]
    pub const fn bits(&self) -> StoredBits {
        self.bits
    }

    /// Write one caller-supplied byte per stored sample.
    ///
    /// `indexed` has one byte per pattern in [`Self::entries`]. That byte is
    /// the caller's quantisation of the display value. This function only
    /// selects it from the container's masked bits.
    ///
    /// # Errors
    ///
    /// [`PixelError::DestinationLength`] when `indexed` is not one byte per
    /// pattern.
    /// [`PixelError::SourceLength`] when `source` is not one container per
    /// destination sample.
    /// [`PixelError::LengthOverflow`] when that product does not fit `usize`.
    #[must_use = "a map error the caller drops writes no display byte"]
    pub fn map_containers(
        &self,
        byte_order: ByteOrder,
        source: &[u8],
        indexed: &[u8],
        destination: &mut [u8],
    ) -> Result<(), PixelError> {
        if indexed.len() != self.entries.len() {
            return Err(PixelError::DestinationLength);
        }
        let bytes_per_sample = usize::from(self.bits.bits_allocated() / 8);
        let expected = destination
            .len()
            .checked_mul(bytes_per_sample)
            .ok_or(PixelError::LengthOverflow)?;
        if source.len() != expected {
            return Err(PixelError::SourceLength);
        }
        if self.bits.bits_stored() == 16
            && self.bits.bits_allocated() == 16
            && byte_order == ByteOrder::LittleEndian
        {
            return map_grey16_le(source, indexed, destination);
        }
        for (container, output) in source
            .chunks_exact(bytes_per_sample)
            .zip(destination.iter_mut())
        {
            let raw = read_container(container, byte_order)?;
            let pattern = self.bits.meaningful_bits(raw);
            let index = usize::try_from(pattern).map_err(|_| PixelError::DestinationLength)?;
            *output = indexed
                .get(index)
                .copied()
                .ok_or(PixelError::DestinationLength)?;
        }
        Ok(())
    }
}

/// Little-endian 16-bit samples whose stored width is the whole container.
fn map_grey16_le(source: &[u8], indexed: &[u8], destination: &mut [u8]) -> Result<(), PixelError> {
    if indexed.len() != 65_536 {
        return Err(PixelError::DestinationLength);
    }
    for (container, output) in source.chunks_exact(2).zip(destination.iter_mut()) {
        let Some([low, high]) = container.first_chunk::<2>() else {
            return Err(PixelError::SourceLength);
        };
        let index = usize::from(u16::from_le_bytes([*low, *high]));
        *output = indexed
            .get(index)
            .copied()
            .ok_or(PixelError::DestinationLength)?;
    }
    Ok(())
}

fn apply_window(
    x: f32,
    center: f32,
    width: f32,
    function: VoiFunction,
    ymin: f32,
    ymax: f32,
) -> f32 {
    let range = ymax - ymin;
    match function {
        VoiFunction::Linear => {
            let adjusted_center = center - 0.5;
            let adjusted_width = width - 1.0;
            let lower = adjusted_center - adjusted_width / 2.0;
            let upper = adjusted_center + adjusted_width / 2.0;
            if x <= lower {
                ymin
            } else if x > upper {
                ymax
            } else {
                ((x - adjusted_center) / adjusted_width + 0.5) * range + ymin
            }
        }
        VoiFunction::LinearExact => {
            let lower = center - width / 2.0;
            let upper = center + width / 2.0;
            if x <= lower {
                ymin
            } else if x > upper {
                ymax
            } else {
                ((x - center) / width + 0.5) * range + ymin
            }
        }
        VoiFunction::Sigmoid => {
            // `ocelli-pixel` is `no_std`, where scalar `f32::exp` is not
            // available. glam is already configured with its libm backend and
            // exposes the same operation without adding a second math policy.
            let exponent = Vec2::splat(-4.0 * (x - center) / width).exp().x;
            range / (1.0 + exponent) + ymin
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::{LutDescriptor, ModalityTransform, VoiFunction, VoiTransform};
    use crate::{PixelError, lut::modality};
    use ocelli_core::{Modality, Stored};

    #[test]
    fn malformed_lut_descriptors_are_refused() {
        assert_eq!(
            LutDescriptor::new(2, 0, 16, vec![1.0]),
            Err(PixelError::InvalidLutLength)
        );
        assert_eq!(
            LutDescriptor::new(1, 0, 12, vec![1.0]),
            Err(PixelError::InvalidLutBits)
        );
        assert_eq!(
            LutDescriptor::new(1, 0, 16, vec![f32::NAN]),
            Err(PixelError::NonFiniteLutValue)
        );
        assert_eq!(
            LutDescriptor::new(1, 65_536, 16, vec![1.0]),
            Err(PixelError::InvalidLutFirstInput)
        );
    }

    #[test]
    fn malformed_rescale_and_window_evidence_is_refused() {
        assert_eq!(
            ModalityTransform::new(None, Some(1.0), None),
            Err(PixelError::MissingRescale)
        );
        assert_eq!(
            ModalityTransform::new(None, Some(f32::NAN), Some(0.0)),
            Err(PixelError::InvalidRescale)
        );
        assert_eq!(
            VoiTransform::new(
                None,
                &[1.0, 2.0],
                &[3.0],
                0,
                VoiFunction::Linear,
                0.0,
                255.0
            ),
            Err(PixelError::MismatchedWindowMultiplicity)
        );
        assert_eq!(
            VoiTransform::new(None, &[1.0], &[3.0], 1, VoiFunction::Linear, 0.0, 255.0),
            Err(PixelError::WindowIndexOutOfRange)
        );
    }

    #[test]
    fn mapping_refuses_mismatched_destination_before_writing() {
        let transform = ModalityTransform::new(None, Some(2.0), Some(1.0));
        assert!(transform.is_ok());
        let Ok(transform) = transform else { return };
        let mut output = [Modality(77.0)];
        assert_eq!(
            transform.map_into(&[Stored(1.0), Stored(2.0)], &mut output),
            Err(PixelError::DestinationLength)
        );
        assert_eq!(output[0].0.to_bits(), 77.0_f32.to_bits());
    }

    #[test]
    fn free_modality_function_has_the_hld_signature_and_formula() {
        assert_eq!(
            modality(Stored(5.0), 2.0, -3.0).0.to_bits(),
            7.0_f32.to_bits()
        );
    }
}

/// The three named windows. Each one is `LINEAR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowPreset {
    /// Centre 40, width 400. HLD section 18.3.
    SoftTissue,
    /// Centre -600, width 1500. A plan number, not a clinical standard.
    Lung,
    /// Centre 300, width 1500. A plan number, not a clinical standard.
    Bone,
}

impl WindowPreset {
    /// Centre in modality units.
    ///
    /// Soft tissue is 40, from HLD section 18.3. Lung and bone are the
    /// plan numbers on this enum. The page must not keep a second copy.
    #[must_use]
    pub const fn center(self) -> f32 {
        match self {
            Self::SoftTissue => 40.0,
            Self::Lung => -600.0,
            Self::Bone => 300.0,
        }
    }

    /// Width in modality units.
    ///
    /// Soft tissue is 400, from HLD section 18.3. Lung and bone are the
    /// plan numbers on this enum.
    #[must_use]
    pub const fn width(self) -> f32 {
        match self {
            Self::SoftTissue => 400.0,
            Self::Lung => 1500.0,
            Self::Bone => 1500.0,
        }
    }
}
