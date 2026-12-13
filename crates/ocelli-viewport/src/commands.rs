//! Packed stack commands. HLD section 17.1.
//!
//! The envelope is little-endian `[u16 kind][u16 viewport_id][u32 payload_len]`.
//! Kind 0 is invalid. Ids 1 to 11 follow `STACK_COMMANDS`. A batch is checked
//! before any of it is written. `View`, presentation and scroll stay as they
//! were when any command in the batch is refused.

use alloc::vec::Vec;

use ocelli_core::{Canvas, Pt};
use ocelli_pixel::{
    LutChain, ModalityTransform, PhotometricInterpretation, PresentationLutEvidence,
    PresentationLutShape, VoiFunction, VoiTransform,
};

use crate::boundary::{
    COLORMAP_GREY, COLORMAP_STOPS, FLAG_ERROR, FLAG_INVERT, FLAG_LOADING, FLAG_REFINING,
    INVERT_IDENTITY, INVERT_INVERSE, KIND_APPLY_PRESET, KIND_FIT, KIND_FLIP_HORIZONTAL,
    KIND_FLIP_VERTICAL, KIND_PAN, KIND_ROTATE, KIND_SCROLL, KIND_SET_COLORMAP, KIND_SET_INVERT,
    KIND_SET_WINDOW, KIND_ZOOM, PRESET_BONE, PRESET_LUNG, PRESET_SOFT_TISSUE, VOI_FUNCTION_LINEAR,
    VOI_FUNCTION_LINEAR_EXACT, VOI_FUNCTION_SIGMOID, ViewportState, payload_len_of,
};
use crate::presentation::{Colormap, Presentation, PresentationError, WindowPreset};
use crate::scroll::StackSequence;
use crate::view::{self, Radians, View, ViewError, Zoom};

/// Commands in one batch.
pub const MAX_COMMANDS: usize = 64;

/// Bytes in one command buffer, header and payload included.
pub const MAX_COMMAND_BYTES: usize = 4096;

/// Readback bytes. HLD section 17.4.
pub const STATE_BYTES: usize = core::mem::size_of::<ViewportState>();

/// Why [`StackViewport::apply_commands`] wrote nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandError {
    /// The buffer is longer than [`MAX_COMMAND_BYTES`], or it holds more than
    /// [`MAX_COMMANDS`] commands.
    Limit,
    /// A header or a payload ended before its declared length.
    Truncated,
    /// A length did not fit in the address calculation.
    Overflow,
    /// The kind is 0 or any id this table does not name.
    UnknownKind,
    /// `payload_len` is not the length this kind carries.
    BadLength,
    /// The viewport id is not this stack.
    UnknownViewport,
    /// An enum byte was outside its domain.
    BadEnum,
    /// A float was NaN or infinite, or it did not narrow to a finite `f32`.
    NonFinite,
    /// In-process pan z was not zero. The wire pan has no z.
    PanZ,
    /// [`PresentationError::Sequence`].
    Sequence,
    /// [`PresentationError::InvalidWindow`].
    InvalidWindow,
    /// [`PresentationError::Unavailable`].
    Unavailable,
    /// [`StackViewport::write_state`] was given a buffer other than 96 bytes.
    StateLength,
}

#[derive(Clone, Copy)]
enum Parsed {
    Fit {
        width: f64,
        height: f64,
        columns: u32,
        rows: u32,
    },
    Pan {
        x: f64,
        y: f64,
    },
    Zoom {
        factor: f64,
    },
    Rotate {
        radians: f64,
    },
    FlipHorizontal {
        enabled: bool,
    },
    FlipVertical {
        enabled: bool,
    },
    SetWindow {
        centre: f32,
        width: f32,
        function: VoiFunction,
    },
    ApplyPreset {
        preset: WindowPreset,
    },
    SetInvert {
        invert: bool,
    },
    SetColormap {
        colormap: Colormap,
    },
    Scroll {
        step: i32,
    },
}

/// One stack viewport the command channel mutates.
///
/// `video` is the private policy identity of the F-241 coordinator amendment
/// of 2026-11-17. It distinguishes a converted-video viewport from a generic
/// one for command validation and snapshot restore, and it is not a second
/// centre, width or invert: the stored [`Presentation`] is the only window
/// choice either policy has.
#[derive(Debug, Clone)]
pub struct StackViewport {
    id: u16,
    view: View,
    presentation: Presentation,
    scroll: StackSequence,
    columns: u32,
    rows: u32,
    css_width: f64,
    css_height: f64,
    refining: bool,
    loading: bool,
    error: bool,
    generation: u32,
    video: bool,
}

impl StackViewport {
    /// Identity modality, a width-1 linear window, and an empty stack.
    ///
    /// # Errors
    ///
    /// [`CommandError::Unavailable`] when that chain is refused. The inputs
    /// are inside the documented domain, so a refusal is a constructor change.
    pub fn try_identity(id: u16) -> Result<Self, CommandError> {
        let modality = ModalityTransform::new(None, Some(1.0), Some(0.0))
            .map_err(|_| CommandError::Unavailable)?;
        let voi = VoiTransform::new(None, &[40.0], &[1.0], 0, VoiFunction::Linear, 0.0, 255.0)
            .map_err(|_| CommandError::Unavailable)?;
        let chain = LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        )
        .map_err(|_| CommandError::Unavailable)?;
        let presentation = Presentation::new(
            chain,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            Colormap::Grey,
        );
        Ok(Self::new(id, presentation, StackSequence::new(&[])))
    }

    /// Empty camera, the caller's presentation and scroll, and no CSS size yet.
    #[must_use]
    pub fn new(id: u16, presentation: Presentation, scroll: StackSequence) -> Self {
        Self {
            id,
            view: View::new(),
            presentation,
            scroll,
            columns: 0,
            rows: 0,
            css_width: 0.0,
            css_height: 0.0,
            refining: false,
            loading: false,
            error: false,
            generation: 0,
            video: false,
        }
    }

    /// The converted-video viewport's explicit constructor, the F-241
    /// coordinator amendment of 2026-11-17.
    ///
    /// The presentation starts at LINEAR centre 128, width 256, output
    /// `0..=255`, invert off and Grey, and the video policy is set once, here.
    /// Its identity modality and nominal Monochrome2 are a parameter container
    /// for that window and nothing else: they are not the video's DICOM
    /// photometric declaration. The chain is never run on converted
    /// channels, and [`ocelli_pixel::LutChain`] still cannot be constructed
    /// for RGB, but a MONOCHROME2 video's committed Y plane, mpeg2 build,
    /// draws its stored values through this chain, so the window decides
    /// the display the way it does for a stored monochrome image. A caller
    /// that wants a video viewport must name this constructor; the
    /// dedicated wasm video factory chooses it exactly once, before any
    /// allocation or command.
    ///
    /// # Errors
    ///
    /// [`CommandError::Unavailable`] when that chain is refused. The inputs
    /// are inside the documented domain, so a refusal is a constructor change.
    pub fn try_video(id: u16) -> Result<Self, CommandError> {
        let modality = ModalityTransform::new(None, Some(1.0), Some(0.0))
            .map_err(|_| CommandError::Unavailable)?;
        let voi = VoiTransform::new(None, &[128.0], &[256.0], 0, VoiFunction::Linear, 0.0, 255.0)
            .map_err(|_| CommandError::Unavailable)?;
        let chain = LutChain::new(
            modality,
            voi,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
        )
        .map_err(|_| CommandError::Unavailable)?;
        let presentation = Presentation::new(
            chain,
            PhotometricInterpretation::Monochrome2,
            PresentationLutEvidence::Absent,
            Colormap::Grey,
        );
        let mut viewport = Self::new(id, presentation, StackSequence::new(&[]));
        viewport.video = true;
        Ok(viewport)
    }

    /// Whether this viewport carries the converted-video policy.
    ///
    /// The dedicated video constructor set it, and nothing restores or
    /// replaces it: a snapshot restore keeps the policy marker.
    #[must_use]
    pub const fn is_video(&self) -> bool {
        self.video
    }

    /// The viewport id carried in every command header.
    #[must_use]
    pub const fn id(&self) -> u16 {
        self.id
    }

    /// The camera a measurement reads. Commands are the writer.
    #[must_use]
    pub const fn view(&self) -> &View {
        &self.view
    }

    /// The presentation a renderer reads.
    #[must_use]
    pub const fn presentation(&self) -> &Presentation {
        &self.presentation
    }

    /// The scroll sequence.
    #[must_use]
    pub const fn scroll(&self) -> &StackSequence {
        &self.scroll
    }

    /// Install an ordered source sequence without replacing camera or presentation.
    pub fn replace_stack(&mut self, sequence: StackSequence) {
        self.loading = !sequence.is_empty();
        self.scroll = sequence;
    }

    /// The selected frame is unavailable until its bulk input commits.
    pub const fn set_loading(&mut self, loading: bool) {
        self.loading = loading;
    }

    /// CSS width last written by Fit.
    #[must_use]
    pub const fn css_width(&self) -> f64 {
        self.css_width
    }

    /// CSS height last written by Fit.
    #[must_use]
    pub const fn css_height(&self) -> f64 {
        self.css_height
    }

    /// Columns last written by Fit. Zero before the first Fit.
    #[must_use]
    pub const fn columns(&self) -> u32 {
        self.columns
    }

    /// Rows last written by Fit.
    #[must_use]
    pub const fn rows(&self) -> u32 {
        self.rows
    }

    /// Flag bit 3. F-X003 sets this while a reduced frame is on screen.
    pub const fn set_refining(&mut self, refining: bool) {
        self.refining = refining;
    }

    /// Generation copied into a Presented event.
    pub const fn set_generation(&mut self, generation: u32) {
        self.generation = generation;
    }

    /// Generation last stored.
    #[must_use]
    pub const fn generation(&self) -> u32 {
        self.generation
    }

    /// Section 17.4 flags. Bit 0 invert, bit 1 loading, bit 2 error, bit 3 refining.
    #[must_use]
    pub const fn flags(&self) -> u32 {
        let invert = if self.presentation.explicit_inverse() {
            FLAG_INVERT
        } else {
            0
        };
        let loading = if self.loading { FLAG_LOADING } else { 0 };
        let error = if self.error { FLAG_ERROR } else { 0 };
        let refining = if self.refining { FLAG_REFINING } else { 0 };
        invert | loading | error | refining
    }

    /// Apply every command, or apply none.
    ///
    /// A video viewport validates every staged intermediate in command
    /// order, after each command's own staged application: the first failing
    /// command of the batch decides the error, an existing width refusal
    /// stays [`CommandError::InvalidWindow`] even when an unsupported choice
    /// follows it, a same-command unsupported window with width 0 keeps that
    /// existing [`CommandError::InvalidWindow`], and a successfully applied
    /// unsupported choice stays [`CommandError::Unavailable`] even when a
    /// valid one follows.
    ///
    /// # Errors
    ///
    /// A structural or semantic [`CommandError`]. The stored view, presentation
    /// and scroll are unchanged.
    pub fn apply_commands(&mut self, bytes: &[u8]) -> Result<u32, CommandError> {
        if bytes.len() > MAX_COMMAND_BYTES {
            return Err(CommandError::Limit);
        }
        let (parsed, count) = parse_all(bytes, self.id)?;
        let mut view = self.view;
        let mut presentation = self.presentation.clone();
        let mut scroll = self.scroll.clone();
        let mut fitted = Fitted {
            columns: self.columns,
            rows: self.rows,
            css_width: self.css_width,
            css_height: self.css_height,
        };
        for index in 0..count {
            let Some(command) = parsed.get(index).copied() else {
                return Err(CommandError::Overflow);
            };
            apply_one(
                command,
                &mut view,
                &mut presentation,
                Some(&mut scroll),
                &mut fitted,
            )?;
            if self.video {
                validate_video_candidate(command)?;
            }
        }
        self.view = view;
        self.presentation = presentation;
        self.scroll = scroll;
        self.columns = fitted.columns;
        self.rows = fitted.rows;
        self.css_width = fitted.css_width;
        self.css_height = fitted.css_height;
        u32::try_from(count).map_err(|_| CommandError::Overflow)
    }

    /// Install a VOI LUT Sequence item as stage 2, F-300, through
    /// [`Presentation::install_voi_lut`].
    ///
    /// # Errors
    ///
    /// [`CommandError::Unavailable`] on a video viewport, whose converted
    /// samples carry no VOI LUT, and when the chain cannot be rebuilt. The
    /// stored presentation is unchanged.
    pub fn install_voi_lut(
        &mut self,
        lut: ocelli_pixel::LutDescriptor,
    ) -> Result<(), CommandError> {
        if self.video {
            return Err(CommandError::Unavailable);
        }
        self.presentation
            .install_voi_lut(lut)
            .map_err(CommandError::from)
    }

    /// Replace an installed VOI LUT Sequence item with a window, F-300,
    /// through [`Presentation::remove_voi_lut`]. No item installed is a
    /// successful no-op.
    ///
    /// # Errors
    ///
    /// [`CommandError::InvalidWindow`] or [`CommandError::Unavailable`] as
    /// the presentation refuses. The item stays installed.
    pub fn remove_voi_lut(
        &mut self,
        center: f32,
        width: f32,
        function: VoiFunction,
    ) -> Result<(), CommandError> {
        self.presentation
            .remove_voi_lut(center, width, function)
            .map_err(CommandError::from)
    }

    /// Apply an actual selected-frame presentation batch with its own aspect.
    /// Selection stays on the normal transaction. No source-sized stack clone
    /// or new command/LUT arithmetic is introduced here.
    ///
    /// # Errors
    /// Existing command refusals. Geometry/selection scope refuses Unavailable.
    /// Every refusal preserves camera, presentation and fitted fields.
    pub fn apply_frame_commands_with_aspect(
        &mut self,
        bytes: &[u8],
        columns: u32,
        rows: u32,
        row_step: f64,
        column_step: f64,
    ) -> Result<u32, CommandError> {
        if bytes.len() > MAX_COMMAND_BYTES {
            return Err(CommandError::Limit);
        }
        let (parsed, count) = parse_all(bytes, self.id)?;
        if count == 0 {
            return Ok(0);
        }
        if columns == 0
            || rows == 0
            || !row_step.is_finite()
            || row_step <= 0.0
            || !column_step.is_finite()
            || column_step <= 0.0
        {
            return Err(CommandError::Unavailable);
        }
        // F-300. An installed VOI LUT Sequence item replaces the window, and
        // the presentation layer already refuses a window or a preset under
        // it with `Sequence`, so this guard changes no answer and no state.
        // It only saves cloning the table into a candidate that would be
        // discarded. Pan, zoom and every other command still apply, and a
        // Modality LUT never blocks a window, PS3.3 C.11.2.1.2.
        if self.presentation.chain().voi().lut().is_some()
            && parsed.iter().take(count).any(|command| {
                matches!(
                    command,
                    Parsed::SetWindow { .. } | Parsed::ApplyPreset { .. }
                )
            })
        {
            return Err(CommandError::Sequence);
        }
        let mut view = self.view;
        view.set_spacing(column_step, row_step);
        view.set_index_shift(0.0, 0.0);
        let mut presentation = self.presentation.clone();
        let mut fitted = Fitted {
            columns: self.columns,
            rows: self.rows,
            css_width: self.css_width,
            css_height: self.css_height,
        };
        for command in parsed.iter().take(count).copied() {
            if let Parsed::Fit {
                width,
                height,
                columns: fit_columns,
                rows: fit_rows,
            } = command
            {
                if fit_columns != columns || fit_rows != rows {
                    return Err(CommandError::Unavailable);
                }
                view.validate_fit(width, height, columns, rows)
                    .map_err(|_| CommandError::Unavailable)?;
            }
            apply_one(command, &mut view, &mut presentation, None, &mut fitted)?;
            if self.video {
                validate_video_candidate(command)?;
            }
        }
        if fitted.columns != columns
            || fitted.rows != rows
            || !fitted.css_width.is_finite()
            || fitted.css_width <= 0.0
            || !fitted.css_height.is_finite()
            || fitted.css_height <= 0.0
        {
            return Err(CommandError::Unavailable);
        }
        view.checked_camera_matrix(columns, rows)
            .map_err(|_| CommandError::Unavailable)?;
        let applied = u32::try_from(count).map_err(|_| CommandError::Overflow)?;
        self.view = view;
        self.presentation = presentation;
        self.columns = fitted.columns;
        self.rows = fitted.rows;
        self.css_width = fitted.css_width;
        self.css_height = fitted.css_height;
        Ok(applied)
    }

    /// Copy section 17.4 into `out`.
    ///
    /// Camera at 0, centre at 64, width at 68, slice at 72, count at 76,
    /// flags at 80, and padding at 84. A VOI sequence has no window, so those
    /// two floats are zero.
    ///
    /// # Errors
    ///
    /// [`CommandError::StateLength`] when `out` is not 96 bytes.
    pub fn write_state(&self, out: &mut [u8]) -> Result<(), CommandError> {
        if out.len() != STATE_BYTES {
            return Err(CommandError::StateLength);
        }
        let (centre, width) = self
            .presentation
            .chain()
            .voi()
            .window()
            .map(|(centre, width, _function)| (centre, width))
            .unwrap_or((0.0, 0.0));
        let state = ViewportState {
            camera: self.view.camera_matrix(self.columns, self.rows),
            voi_center: centre,
            voi_width: width,
            slice_index: self.scroll.index().unwrap_or(0),
            num_slices: self.scroll.len(),
            flags: self.flags(),
            padding: [0; 3],
        };
        out.copy_from_slice(bytemuck::bytes_of(&state));
        Ok(())
    }

    /// UTF-8 JSON for the camera, the display area and the presentation.
    ///
    /// Scroll, flags and generation are runtime state and are not included.
    /// The record has no camera matrix.
    ///
    /// # Errors
    ///
    /// [`crate::snapshot::SnapshotError::NonFinite`] when a stored value is
    /// NaN or infinite. [`crate::snapshot::SnapshotError::Encode`] when the
    /// serialiser refuses the record.
    pub fn snapshot(&self) -> Result<Vec<u8>, crate::snapshot::SnapshotError> {
        crate::snapshot::encode(self, None)
    }

    /// [`Self::snapshot`] with the frame an installed VOI LUT Sequence item
    /// belongs to, F-300. The binding is recorded only beside an item.
    ///
    /// # Errors
    ///
    /// As [`Self::snapshot`].
    pub fn snapshot_bound(
        &self,
        binding: Option<crate::snapshot::VoiBinding>,
    ) -> Result<Vec<u8>, crate::snapshot::SnapshotError> {
        crate::snapshot::encode(self, binding)
    }

    /// Replace the camera, the display area and the presentation.
    ///
    /// Scroll, flags, generation and the viewport id stay. A refusal assigns
    /// nothing. The chain is rebuilt through [`ocelli_pixel::LutChain::new`].
    /// A video viewport decodes first, then validates the complete candidate
    /// before assigning anything, and the policy marker is never restored.
    ///
    /// # Errors
    ///
    /// A [`crate::snapshot::SnapshotError`]. The stored view and presentation
    /// are unchanged. A video viewport refuses an otherwise valid generic
    /// shape with [`crate::snapshot::SnapshotError::ChainUnavailable`];
    /// structural decode errors keep their own codes.
    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), crate::snapshot::SnapshotError> {
        let decoded = crate::snapshot::decode(bytes)?;
        self.assign_snapshot(decoded)
    }

    /// Restore a snapshot whose VOI LUT Sequence item, if it has one, is
    /// installed only when `resolve` says its frame is displayed, F-300.
    ///
    /// `resolve` receives the record's binding. `Ok(None)` installs the item
    /// as recorded, and is honoured only for a bound item, since a table no
    /// frame owns is never installed. `Ok(Some(window))` strips the item and
    /// restores that window in its place. Returns the binding of an
    /// installed item.
    ///
    /// # Errors
    ///
    /// As [`Self::restore`], `resolve`'s own refusal, and
    /// [`crate::snapshot::SnapshotError::ChainUnavailable`] for an unbound
    /// item `resolve` would keep or a window it cannot take. A refusal
    /// changes nothing.
    pub fn restore_bound(
        &mut self,
        bytes: &[u8],
        resolve: impl FnOnce(
            Option<crate::snapshot::VoiBinding>,
        )
            -> Result<Option<(f32, f32, VoiFunction)>, crate::snapshot::SnapshotError>,
    ) -> Result<Option<crate::snapshot::VoiBinding>, crate::snapshot::SnapshotError> {
        let mut decoded = crate::snapshot::decode(bytes)?;
        let mut kept = None;
        if decoded.presentation.chain().voi().lut().is_some() {
            match resolve(decoded.binding)? {
                None => {
                    kept = Some(
                        decoded
                            .binding
                            .ok_or(crate::snapshot::SnapshotError::ChainUnavailable)?,
                    );
                }
                Some((center, width, function)) => decoded
                    .presentation
                    .remove_voi_lut(center, width, function)
                    .map_err(|_| crate::snapshot::SnapshotError::ChainUnavailable)?,
            }
        }
        self.assign_snapshot(decoded)?;
        Ok(kept)
    }

    fn assign_snapshot(
        &mut self,
        decoded: crate::snapshot::DecodedSnapshot,
    ) -> Result<(), crate::snapshot::SnapshotError> {
        if self.video && !video_candidate_is_compatible(&decoded.presentation) {
            return Err(crate::snapshot::SnapshotError::ChainUnavailable);
        }
        self.view = decoded.view;
        self.presentation = decoded.presentation;
        self.columns = decoded.columns;
        self.rows = decoded.rows;
        self.css_width = decoded.css_width;
        self.css_height = decoded.css_height;
        Ok(())
    }
}

/// The complete compatible snapshot candidate of a video viewport, the F-241
/// coordinator amendment of 2026-11-17.
///
/// Identity rescale 1/0, no modality or VOI LUT sequence, a finite LINEAR
/// width of at least 1, output range `0..=255`, nominal Monochrome2, Grey,
/// and absent or explicit Identity/Inverse presentation evidence. Every other
/// valid generic shape refuses with
/// [`crate::snapshot::SnapshotError::ChainUnavailable`]; the decode's own
/// structural errors are the caller's, before this runs. Restoring never
/// replaces the policy marker, because the marker is not part of the record.
fn video_candidate_is_compatible(presentation: &Presentation) -> bool {
    let chain = presentation.chain();
    let modality = chain.modality();
    if modality.lut().is_some() || modality.rescale() != Some((1.0, 0.0)) {
        return false;
    }
    let voi = chain.voi();
    if voi.lut().is_some() {
        return false;
    }
    let Some((_, width, VoiFunction::Linear)) = voi.window() else {
        return false;
    };
    if !width.is_finite() || width < 1.0 {
        return false;
    }
    if voi.output_range() != (0.0, 255.0) {
        return false;
    }
    if presentation.photometric() != PhotometricInterpretation::Monochrome2 {
        return false;
    }
    if presentation.colormap() != Colormap::Grey {
        return false;
    }
    matches!(
        presentation.evidence(),
        PresentationLutEvidence::Absent
            | PresentationLutEvidence::Shape(PresentationLutShape::Identity)
            | PresentationLutEvidence::Shape(PresentationLutShape::Inverse)
    )
}

struct Fitted {
    columns: u32,
    rows: u32,
    css_width: f64,
    css_height: f64,
}

/// The policy refusal of one staged command of a video batch, the F-241
/// coordinator amendment of 2026-11-17.
///
/// Known `LINEAR_EXACT` and `SIGMOID` windows and the `Stops` colormap are
/// unsupported video choices and refuse with
/// [`CommandError::Unavailable`]. The check runs once per staged command,
/// in command order and AFTER that command's own staged application, so a
/// successfully applied unsupported choice refuses immediately and no later
/// LINEAR or Grey operation can launder it, while a command whose existing
/// semantics already refuse keeps that error: a SIGMOID or `LINEAR_EXACT`
/// window with width 0 is [`CommandError::InvalidWindow`] from the existing
/// presentation domain check, not [`CommandError::Unavailable`]. The
/// existing width, finite-narrowing and structural refusals keep their own
/// errors and run where they always ran. Nothing is assigned live until the
/// whole batch has passed. The three presets are numeric LINEAR windows and
/// stay allowed.
fn validate_video_candidate(command: Parsed) -> Result<(), CommandError> {
    match command {
        Parsed::SetWindow { function, .. } if !matches!(function, VoiFunction::Linear) => {
            Err(CommandError::Unavailable)
        }
        Parsed::SetColormap { colormap } if !matches!(colormap, Colormap::Grey) => {
            Err(CommandError::Unavailable)
        }
        _ => Ok(()),
    }
}

fn apply_one(
    command: Parsed,
    view: &mut View,
    presentation: &mut Presentation,
    scroll: Option<&mut StackSequence>,
    fitted: &mut Fitted,
) -> Result<(), CommandError> {
    match command {
        Parsed::Fit {
            width,
            height,
            columns,
            rows,
        } => {
            view.fit(width, height, columns, rows);
            fitted.columns = columns;
            fitted.rows = rows;
            fitted.css_width = width;
            fitted.css_height = height;
        }
        Parsed::Pan { x, y } => match view.set_pan(Pt::<Canvas>::new(x, y, 0.0)) {
            Ok(()) => {}
            Err(ViewError::PanZ) => return Err(CommandError::PanZ),
        },
        Parsed::Zoom { factor } => view.set_zoom(Zoom::new(factor)),
        Parsed::Rotate { radians } => view.set_rotation(Radians::new(radians)),
        Parsed::FlipHorizontal { enabled } => view.set_flip_horizontal(enabled),
        Parsed::FlipVertical { enabled } => view.set_flip_vertical(enabled),
        Parsed::SetWindow {
            centre,
            width,
            function,
        } => presentation
            .set_window(centre, width, function)
            .map_err(CommandError::from)?,
        Parsed::ApplyPreset { preset } => {
            presentation
                .apply_preset(preset)
                .map_err(CommandError::from)?;
        }
        Parsed::SetInvert { invert } => {
            presentation
                .set_invert(invert)
                .map_err(CommandError::from)?;
        }
        Parsed::SetColormap { colormap } => presentation.set_colormap(colormap),
        Parsed::Scroll { step } => scroll.ok_or(CommandError::Unavailable)?.scroll_by(step),
    }
    Ok(())
}

impl From<PresentationError> for CommandError {
    fn from(error: PresentationError) -> Self {
        match error {
            PresentationError::Sequence => Self::Sequence,
            PresentationError::InvalidWindow => Self::InvalidWindow,
            PresentationError::Unavailable => Self::Unavailable,
        }
    }
}

fn parse_all(bytes: &[u8], viewport: u16) -> Result<([Parsed; MAX_COMMANDS], usize), CommandError> {
    let mut parsed = [Parsed::Scroll { step: 0 }; MAX_COMMANDS];
    let mut count = 0;
    let mut offset = 0;
    while offset < bytes.len() {
        if count == MAX_COMMANDS {
            return Err(CommandError::Limit);
        }
        let (command, next) = parse_one(bytes, offset, viewport)?;
        let Some(slot) = parsed.get_mut(count) else {
            return Err(CommandError::Limit);
        };
        *slot = command;
        count = count.saturating_add(1);
        offset = next;
    }
    Ok((parsed, count))
}

fn parse_one(bytes: &[u8], offset: usize, viewport: u16) -> Result<(Parsed, usize), CommandError> {
    let kind = read_u16(bytes, offset)?;
    let id = read_u16(bytes, offset.saturating_add(2))?;
    let payload_len = read_u32(bytes, offset.saturating_add(4))?;
    if id != viewport {
        return Err(CommandError::UnknownViewport);
    }
    let header = offset.checked_add(8).ok_or(CommandError::Overflow)?;
    let len = usize::try_from(payload_len).map_err(|_| CommandError::Overflow)?;
    let end = header.checked_add(len).ok_or(CommandError::Overflow)?;
    if end > bytes.len() {
        return Err(CommandError::Truncated);
    }
    let payload = bytes.get(header..end).ok_or(CommandError::Truncated)?;
    let expected = payload_len_of(kind).ok_or(CommandError::UnknownKind)?;
    if payload_len != expected {
        return Err(CommandError::BadLength);
    }
    let command = decode(kind, payload)?;
    Ok((command, end))
}

fn decode(kind: u16, payload: &[u8]) -> Result<Parsed, CommandError> {
    match kind {
        KIND_FIT => Ok(Parsed::Fit {
            width: finite_f64(read_f64(payload, 0)?)?,
            height: finite_f64(read_f64(payload, 8)?)?,
            columns: read_u32(payload, 16)?,
            rows: read_u32(payload, 20)?,
        }),
        KIND_PAN => Ok(Parsed::Pan {
            x: finite_f64(read_f64(payload, 0)?)?,
            y: finite_f64(read_f64(payload, 8)?)?,
        }),
        KIND_ZOOM => Ok(Parsed::Zoom {
            factor: finite_f64(read_f64(payload, 0)?)?,
        }),
        KIND_ROTATE => Ok(Parsed::Rotate {
            radians: finite_f64(read_f64(payload, 0)?)?,
        }),
        KIND_FLIP_HORIZONTAL => Ok(Parsed::FlipHorizontal {
            enabled: flag(first(payload)?)?,
        }),
        KIND_FLIP_VERTICAL => Ok(Parsed::FlipVertical {
            enabled: flag(first(payload)?)?,
        }),
        KIND_SET_WINDOW => {
            let centre = finite_f32(read_f64(payload, 0)?)?;
            let width = finite_f32(read_f64(payload, 8)?)?;
            let function = voi_function(byte_at(payload, 16)?)?;
            Ok(Parsed::SetWindow {
                centre,
                width,
                function,
            })
        }
        KIND_APPLY_PRESET => Ok(Parsed::ApplyPreset {
            preset: preset(first(payload)?)?,
        }),
        KIND_SET_INVERT => Ok(Parsed::SetInvert {
            invert: flag(first(payload)?)?,
        }),
        KIND_SET_COLORMAP => Ok(Parsed::SetColormap {
            colormap: colormap(first(payload)?)?,
        }),
        KIND_SCROLL => Ok(Parsed::Scroll {
            step: read_i32(payload, 0)?,
        }),
        _ => Err(CommandError::UnknownKind),
    }
}

fn finite_f64(value: f64) -> Result<f64, CommandError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(CommandError::NonFinite)
    }
}

fn finite_f32(value: f64) -> Result<f32, CommandError> {
    let narrowed = view::f32_from_f64(finite_f64(value)?);
    if narrowed.is_finite() {
        Ok(narrowed)
    } else {
        Err(CommandError::NonFinite)
    }
}

fn flag(value: u8) -> Result<bool, CommandError> {
    match value {
        INVERT_IDENTITY => Ok(false),
        INVERT_INVERSE => Ok(true),
        _ => Err(CommandError::BadEnum),
    }
}

fn voi_function(value: u8) -> Result<VoiFunction, CommandError> {
    match value {
        VOI_FUNCTION_LINEAR => Ok(VoiFunction::Linear),
        VOI_FUNCTION_LINEAR_EXACT => Ok(VoiFunction::LinearExact),
        VOI_FUNCTION_SIGMOID => Ok(VoiFunction::Sigmoid),
        _ => Err(CommandError::BadEnum),
    }
}

fn preset(value: u8) -> Result<WindowPreset, CommandError> {
    match value {
        PRESET_SOFT_TISSUE => Ok(WindowPreset::SoftTissue),
        PRESET_LUNG => Ok(WindowPreset::Lung),
        PRESET_BONE => Ok(WindowPreset::Bone),
        _ => Err(CommandError::BadEnum),
    }
}

fn colormap(value: u8) -> Result<Colormap, CommandError> {
    match value {
        COLORMAP_GREY => Ok(Colormap::Grey),
        COLORMAP_STOPS => Ok(Colormap::Stops),
        _ => Err(CommandError::BadEnum),
    }
}

fn first(payload: &[u8]) -> Result<u8, CommandError> {
    payload.first().copied().ok_or(CommandError::Truncated)
}

fn byte_at(payload: &[u8], at: usize) -> Result<u8, CommandError> {
    payload.get(at).copied().ok_or(CommandError::Truncated)
}

fn read_u16(bytes: &[u8], at: usize) -> Result<u16, CommandError> {
    let end = at.checked_add(2).ok_or(CommandError::Overflow)?;
    let slot = bytes.get(at..end).ok_or(CommandError::Truncated)?;
    let mut buf = [0_u8; 2];
    buf.copy_from_slice(slot);
    Ok(u16::from_le_bytes(buf))
}

fn read_u32(bytes: &[u8], at: usize) -> Result<u32, CommandError> {
    let end = at.checked_add(4).ok_or(CommandError::Overflow)?;
    let slot = bytes.get(at..end).ok_or(CommandError::Truncated)?;
    let mut buf = [0_u8; 4];
    buf.copy_from_slice(slot);
    Ok(u32::from_le_bytes(buf))
}

fn read_i32(bytes: &[u8], at: usize) -> Result<i32, CommandError> {
    let end = at.checked_add(4).ok_or(CommandError::Overflow)?;
    let slot = bytes.get(at..end).ok_or(CommandError::Truncated)?;
    let mut buf = [0_u8; 4];
    buf.copy_from_slice(slot);
    Ok(i32::from_le_bytes(buf))
}

fn read_f64(bytes: &[u8], at: usize) -> Result<f64, CommandError> {
    let end = at.checked_add(8).ok_or(CommandError::Overflow)?;
    let slot = bytes.get(at..end).ok_or(CommandError::Truncated)?;
    let mut buf = [0_u8; 8];
    buf.copy_from_slice(slot);
    Ok(f64::from_le_bytes(buf))
}

#[cfg(test)]
mod snapshot_access {
    use super::StackViewport;
    use crate::snapshot::SnapshotError;
    use crate::view::Zoom;

    #[test]
    fn a_non_finite_zoom_is_refused_before_any_bytes() {
        let built = StackViewport::try_identity(1);
        assert!(built.is_ok());
        let Ok(mut viewport) = built else {
            return;
        };
        viewport.view.set_zoom(Zoom::new(f64::NAN));
        assert!(matches!(viewport.snapshot(), Err(SnapshotError::NonFinite)));
        assert_eq!(viewport.generation(), 0);
        assert_eq!(viewport.flags(), 0);
    }
}
