//! The native display provider, F-246 slice A.
//!
//! One per-request display raster for the local preview route. Nearest and
//! Linear sample the held frame's own stored samples through the same window
//! selection, chain, mask and quantizers the source-size preview uses, so
//! the only difference between a display reply and its preview is the
//! sampling grid. The blend weights are the render crate's
//! [`blend_points`] and the Nearest texel is the render crate's
//! [`texel_of`], so no pixel or geometry arithmetic exists twice. No pixel
//! value crosses to JavaScript.

use ocelli_core::Stored;
use ocelli_pixel::{ColourWindow, Rgb, VoiFunction};
use ocelli_render::{
    Interpolation, RasterColor, blend_points, byte_from_channel, display_index,
    stored_colour_is_a_display_byte, texel_of,
};
use ocelli_viewport::view::f32_from_f64;

use crate::colour::{self, ColourRecipe, ColourUnavailableReason};
use crate::held::Workspace;
use crate::preview::{
    DisplayMask, FrameRequest, HeldFrame, MAX_PIXELS, Preview, PreviewDecodeRefusal, PreviewError,
    Recipe, RenderedWindow, ShutterState, decode_held_with_status, display_byte, display_mask,
    finish_preview_with, fit_exact, monochrome_chain, validate_frame_request,
};

/// A display draw one preview request carries, F-246 slice A.
///
/// `mode` is the interpolation the request chose and `target` is the
/// unrotated device extent of the whole drawn image. Pan, crop, rotation and
/// flips are shell placement of this output, not sampling inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayRequest {
    /// The committed interpolation for this request.
    pub mode: Interpolation,
    /// Target device columns and rows, each at least 1.
    pub target: [u32; 2],
}

/// Why a display request could not be built. No variant carries a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayRequestError {
    /// The mode is not one of the two declared modes.
    Mode,
    /// The target extent is empty, or its checked product overflows.
    Extent,
    /// The target is larger than the preview will draw.
    TooLarge,
}

impl DisplayRequest {
    /// Build one display request from the three header values.
    ///
    /// The mode is the uniform value, `0` Nearest and `1` Linear. The target
    /// extent must be positive, must not overflow its checked product and
    /// must stay within the preview's own pixel cap.
    ///
    /// # Errors
    ///
    /// [`DisplayRequestError::Mode`] for a mode other than 0 or 1,
    /// [`DisplayRequestError::Extent`] for a zero axis or a checked product
    /// overflow, and [`DisplayRequestError::TooLarge`] above that cap.
    pub fn new(mode: u32, width: u32, height: u32) -> Result<Self, DisplayRequestError> {
        let mode = Interpolation::from_mode(mode).map_err(|_| DisplayRequestError::Mode)?;
        if width == 0 || height == 0 {
            return Err(DisplayRequestError::Extent);
        }
        let product = u64::from(width) * u64::from(height);
        if product > u64::from(u32::MAX) {
            return Err(DisplayRequestError::Extent);
        }
        if product > u64::from(MAX_PIXELS) {
            return Err(DisplayRequestError::TooLarge);
        }
        Ok(Self {
            mode,
            target: [width, height],
        })
    }

    /// The zero and overlarge checks one render repeats, so a request built
    /// by another path cannot bypass them. An empty target carries the
    /// route's own display-request token, not the window's.
    fn validate(&self) -> Result<(), PreviewError> {
        if self.target[0] == 0 || self.target[1] == 0 {
            return Err(PreviewError::DisplayExtent);
        }
        let product = u64::from(self.target[0]) * u64::from(self.target[1]);
        if product > u64::from(MAX_PIXELS) {
            return Err(PreviewError::TooLarge);
        }
        Ok(())
    }
}

/// One display reply: the drawn target bytes beside the source extent.
///
/// `source` is the held frame's own extent, which the reply writes to
/// `X-Ocelli-Source-Width` and `X-Ocelli-Source-Height`. `preview` carries
/// the target extent in its `width` and `height` and the target bytes in its
/// `grey`, while its facts, calibration and window labels stay the source
/// frame's, so a target extent never becomes a stored image dimension.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayPreview {
    /// The held frame's own columns and rows.
    pub source: [u32; 2],
    /// The drawn display frame at the target extent.
    pub preview: Preview,
}

/// Render one held frame at a display request's target extent.
///
/// The whole unrotated image is rasterized, never a cropped viewport. For
/// target pixel `(dx, dy)` the source corner-origin coordinate is
/// `((dx + 0.5) * sourceWidth / targetWidth, (dy + 0.5) * sourceHeight /
/// targetHeight)`. Nearest passes that coordinate to [`texel_of`]. Linear
/// subtracts 0.5 on both axes and passes the result to [`blend_points`].
///
/// The monochrome window resolves once through the existing preview
/// selection and every corner reads its stored sample through `stored_at`.
/// Nearest keeps the local preview's byte-then-user-invert rule. Linear
/// interpolates final display floats, with the user invert applied to each
/// unmasked float before any mask substitution and one quantization after
/// the blend. Mask values are final display values and are never inverted.
/// A corner footprint that leaves the image draws opaque black and is never
/// clamped. A corner whose stored sample or mapped row cannot be read is a
/// named refusal, never a black byte: the kernel only ever asks for in-range
/// texels, so a failed read is never a footprint outside the image.
///
/// # Errors
///
/// Returns [`PreviewError`] when the frame, the window, the target or a
/// corner's own read cannot be drawn. A refusal leaves the last usable reply
/// to the caller.
pub(crate) fn render_display_held(
    held: &HeldFrame,
    request: FrameRequest,
    display: DisplayRequest,
    workspace: &mut Workspace,
) -> Result<DisplayPreview, PreviewError> {
    held.validate_owner()?;
    display.validate()?;
    if request.filter.is_some() {
        return Err(PreviewError::FilterUnavailable);
    }
    let source = [held.width, held.height];
    let recipe = match &held.recipe {
        Ok(recipe) => recipe,
        Err(error) => return Err(*error),
    };
    let preview = match recipe {
        Recipe::Monochrome(recipe) => {
            monochrome_display(held, recipe, request, display, workspace)?
        }
        Recipe::Colour(recipe) => colour_display(held, recipe, request, display, workspace)?,
    };
    Ok(DisplayPreview { source, preview })
}

/// The target-pixel coordinate mapping, computed once per request.
struct DisplayGrid {
    source: [u32; 2],
    target: [u32; 2],
}

impl DisplayGrid {
    /// The corner-origin source coordinate of target pixel `(dx, dy)`.
    ///
    /// The arithmetic runs in `f64`, where every `u32` is exact, and the
    /// Linear point converts to the `f32` the kernel takes.
    fn corner_origin(&self, dx: u32, dy: u32) -> (f64, f64) {
        let sx = (f64::from(dx) + 0.5) * f64::from(self.source[0]) / f64::from(self.target[0]);
        let sy = (f64::from(dy) + 0.5) * f64::from(self.source[1]) / f64::from(self.target[1]);
        (sx, sy)
    }

    /// The source pixel index of one texel, for the mask lookup.
    fn pixel_index(&self, column: u32, row: u32) -> Option<usize> {
        let width = usize::try_from(self.source[0]).ok()?;
        let column = usize::try_from(column).ok()?;
        let row = usize::try_from(row).ok()?;
        row.checked_mul(width)?.checked_add(column)
    }
}

/// The mask outcome one display reply reports, F-246 slice A review pass 3,
/// D1. A request whose `hide_presentation_mask` is set draws no mask, so it
/// reports overlay bits 0 and [`ShutterState::None`], the defaults the
/// source-size path reports for that request through `finish_preview`,
/// never the outcome of the mask it skipped.
fn reported_mask_outcome(resolved: &DisplayMask, request: &FrameRequest) -> (u32, ShutterState) {
    if request.hide_presentation_mask {
        (0, ShutterState::None)
    } else {
        (resolved.bits, resolved.state)
    }
}

/// Draw the monochrome display, F-246 slice A.
///
/// The window resolves once through [`monochrome_chain`], the same
/// selection the source-size preview resolves. Every corner reads its
/// stored sample through `stored_at` and its display float through the
/// chain's own operation order. Nearest keeps the byte-then-user-invert
/// rule. Linear blends the final display floats, inverted per unmasked
/// float before any mask substitution, and quantizes once.
fn monochrome_display(
    held: &HeldFrame,
    recipe: &crate::preview::MonochromeRecipe,
    request: FrameRequest,
    display: DisplayRequest,
    workspace: &mut Workspace,
) -> Result<Preview, PreviewError> {
    let (chain, window, _chain_us) = monochrome_chain(held, recipe, request)?;
    let resolved = display_mask(held);
    let mask = if request.hide_presentation_mask {
        None
    } else {
        Some(&resolved)
    };
    let grid = DisplayGrid {
        source: [held.width, held.height],
        target: display.target,
    };
    let len = usize::try_from(display.target[0])
        .ok()
        .and_then(|width| width.checked_mul(usize::try_from(display.target[1]).ok()?))
        .ok_or(PreviewError::TooLarge)?;
    fit_exact(&mut workspace.grey, len)?;
    let grey = &mut workspace.grey;
    let columns = usize::try_from(display.target[0]).ok().unwrap_or(1);
    let corner = MonoCorner {
        held,
        chain: &chain,
        invert: request.invert,
        mask,
        grid: &grid,
    };
    for (dy, row) in grey.chunks_exact_mut(columns).enumerate() {
        for (dx, slot) in row.iter_mut().enumerate() {
            let (sx, sy) = grid.corner_origin(
                u32::try_from(dx).unwrap_or(0),
                u32::try_from(dy).unwrap_or(0),
            );
            *slot = match display.mode {
                Interpolation::Nearest => {
                    match (texel_of(sx, held.width), texel_of(sy, held.height)) {
                        (Some(column), Some(row)) => mono_corner_byte(&corner, column, row)?,
                        // No texel reads there, so the pixel draws opaque
                        // black, AC4.
                        (None, _) | (_, None) => 0,
                    }
                }
                Interpolation::Linear => {
                    let x = f32_from_f64(sx - 0.5);
                    let y = f32_from_f64(sy - 0.5);
                    // A corner provider's refusal lands here and turns into
                    // the route's own named refusal below. The kernel's own
                    // `Outside` is the only error that draws black.
                    let mut failed: Option<PreviewError> = None;
                    let blended = blend_points(held.width, held.height, x, y, |column, row| {
                        mono_corner_float(&corner, column, row, &mut failed)
                    });
                    if let Some(error) = failed {
                        return Err(error);
                    }
                    match blended {
                        Ok(value) => display_byte(value)?,
                        // A footprint that leaves the image draws opaque
                        // black and is never clamped, AC4.
                        Err(_) => 0,
                    }
                }
            };
        }
    }
    finish_preview_with(
        held,
        request,
        std::mem::take(grey),
        window,
        1,
        false,
        false,
        display.target,
        reported_mask_outcome(&resolved, &request),
    )
}

/// The fixed inputs one monochrome corner reads, F-246.
struct MonoCorner<'a> {
    held: &'a HeldFrame,
    chain: &'a ocelli_pixel::LutChain,
    invert: bool,
    mask: Option<&'a DisplayMask>,
    grid: &'a DisplayGrid,
}

/// The byte one Nearest corner draws, PS3.3 C.11.2.1.2's output byte.
///
/// A masked corner draws its mask display value uninverted. Otherwise the
/// chain display float rounds once and the user invert applies to the byte,
/// the local preview's own rule. A corner read or byte rounding failure is
/// the route's named refusal, never a black byte.
///
/// # Errors
///
/// [`PreviewError`] when the corner's stored sample cannot be read or its
/// display float is not a byte, the same refusals the source-size draw gives.
fn mono_corner_byte(corner: &MonoCorner<'_>, column: u32, row: u32) -> Result<u8, PreviewError> {
    if let Some(value) = mono_mask_value(corner.held, corner.mask, corner.grid, column, row)? {
        return Ok(u8::try_from(display_index(value, 255)).unwrap_or(0));
    }
    let stored = crate::value::stored_at(corner.held, column, row)?;
    let mut byte = display_byte(corner.chain.apply(stored).0)?;
    if corner.invert {
        byte = 255 - byte;
    }
    Ok(byte)
}

/// The final display float one Linear corner contributes.
///
/// A masked corner contributes its mask display value as a float, never
/// inverted. Otherwise the chain display float carries the user invert as a
/// float, `255 - display`, before the blend and the one quantization. A
/// corner read failure writes the refusal into `failed` and contributes
/// `None`, so the caller can refuse by name instead of drawing black.
fn mono_corner_float(
    corner: &MonoCorner<'_>,
    column: u32,
    row: u32,
    failed: &mut Option<PreviewError>,
) -> Option<f32> {
    match mono_mask_value(corner.held, corner.mask, corner.grid, column, row) {
        Ok(Some(value)) => return Some(value),
        Ok(None) => {}
        Err(error) => {
            if failed.is_none() {
                *failed = Some(error);
            }
            return None;
        }
    }
    match crate::value::stored_at(corner.held, column, row) {
        Ok(stored) => {
            let display = corner.chain.apply(stored).0;
            Some(if corner.invert {
                255.0 - display
            } else {
                display
            })
        }
        Err(error) => {
            if failed.is_none() {
                *failed = Some(error);
            }
            None
        }
    }
}

/// The grey mask display value of one source texel, when the mask draws it.
///
/// A mask hit always has display bytes: `display_mask` stores
/// `overlay: Some` for the only mask a hit can come from, an `Ok(Some)`
/// `held.mask`, and a shutter hit falls back to those bytes, so the empty
/// case cannot occur. The source-size post-pass refuses it `decode`
/// nonetheless, and this display draw refuses the same name rather than
/// falling through to the stored sample, so the monochrome draw agrees with
/// the post-pass and with the colour corner.
fn mono_mask_value(
    held: &HeldFrame,
    mask: Option<&DisplayMask>,
    grid: &DisplayGrid,
    column: u32,
    row: u32,
) -> Result<Option<f32>, PreviewError> {
    let Some(mask) = mask else {
        return Ok(None);
    };
    let Some(index) = grid.pixel_index(column, row) else {
        return Ok(None);
    };
    let Ok(pixel) = u32::try_from(index) else {
        return Ok(None);
    };
    let Some(resolved) = held.mask.as_ref().ok() else {
        return Ok(None);
    };
    let Some(mask_frame) = resolved.as_ref() else {
        return Ok(None);
    };
    let Some(hit) = mask_frame.hit(pixel) else {
        return Ok(None);
    };
    match mask.grey_value(hit) {
        Some(value) => Ok(Some(value)),
        None => Err(PreviewError::Decode),
    }
}

/// Draw one posted body at a display request's target extent, F-246 slice A.
///
/// The body decodes with the same decode the source-size `preview_frame`
/// runs, through the same window validation, and the held frame then draws
/// through the display provider the route itself uses. A display draw never
/// allocates a source-size preview first: the only grey the request owns is
/// the target bytes.
///
/// # Errors
///
/// Returns [`PreviewError`] when the window, the decode, the frame or the
/// display target cannot be drawn.
pub fn preview_display_frame(
    bytes: &[u8],
    request: FrameRequest,
    display: DisplayRequest,
) -> Result<DisplayPreview, PreviewError> {
    preview_display_frame_with_status(bytes, request, display).map_err(Into::into)
}

pub(crate) fn preview_display_frame_with_status(
    bytes: &[u8],
    request: FrameRequest,
    display: DisplayRequest,
) -> Result<DisplayPreview, PreviewDecodeRefusal> {
    validate_frame_request(request)?;
    let mut native = Vec::new();
    let mut samples = Vec::new();
    let held = decode_held_with_status(
        bytes,
        request.frame,
        &mut native,
        &mut samples,
        &mut |_| {},
        &mut |_, _| Vec::new(),
    )?;
    let mut workspace = Workspace::default();
    render_display_held(&held, request, display, &mut workspace).map_err(Into::into)
}

/// Draw the palette or ICC colour display, F-246 slice A.
///
/// The window resolves once through [`colour::colour_window`], the same
/// resolution the source-size colour draw makes. The two colour admission
/// checks the source-size draw makes run here too, on the terms each route
/// reaches them: [`RasterColor::supported`] resolves once before the window
/// here, where the source-size draw runs it after [`colour::colour_window`],
/// so a palette that [`RasterColor::supported`] refuses, drawn with a window
/// that [`colour::colour_window`] refuses, answers a different name on each
/// route.
/// The display-byte predicate runs in [`ColourRows::ensure_row`], on the
/// rows this draw reads, where the source-size draw checks every band it
/// unpacks. Bounded one-row bands map through [`colour::map_band`], so
/// stage 4 runs once per needed source row, the
/// channel window runs once per mapped row, and the display channels blend
/// through [`blend_points`] per channel before one quantization per channel.
/// Mask values substitute before the blend as final display bytes and are
/// never windowed, inverted or colormapped. The previous row lives in the
/// workspace's own scratch as three `Stored` slots per pixel, so the draw
/// adds no retained allocation beyond the workspace's counted capacities.
///
/// A prepared video frame refuses: this display samples drawable image
/// frames only.
///
/// # Errors
///
/// [`PreviewError::ColourUnavailable`] when the transform or a mapped row is
/// not a display-byte colour source, the same refusal the source-size draw
/// gives, beside [`colour::colour_window`]'s own refusals.
fn colour_display(
    held: &HeldFrame,
    recipe: &ColourRecipe,
    request: FrameRequest,
    display: DisplayRequest,
    workspace: &mut Workspace,
) -> Result<Preview, PreviewError> {
    let ColourRecipe::Packed(packed) = recipe else {
        return Err(PreviewError::InterpolationSource);
    };
    // The source-size colour draw's own admission, PS3.3 C.7.6.3.1.5 and
    // C.11.15. A palette whose entries are not exact display bytes is refused
    // here, before any pixel, under the same name that draw refuses.
    RasterColor::supported(&packed.transform)
        .map_err(|_| PreviewError::ColourUnavailable(ColourUnavailableReason::Space))?;
    let (window, center, width) = colour::colour_window(request)?;
    let resolved = display_mask(held);
    let mask = if request.hide_presentation_mask {
        None
    } else {
        Some(&resolved)
    };
    let grid = DisplayGrid {
        source: [held.width, held.height],
        target: display.target,
    };
    let pixels = usize::try_from(display.target[0])
        .ok()
        .and_then(|width| width.checked_mul(usize::try_from(display.target[1]).ok()?))
        .ok_or(PreviewError::TooLarge)?;
    let len = pixels.checked_mul(3).ok_or(PreviewError::TooLarge)?;
    fit_exact(&mut workspace.grey, len)?;
    let columns = usize::try_from(held.width).map_err(|_| PreviewError::TooLarge)?;
    let previous_len = columns.checked_mul(3).ok_or(PreviewError::TooLarge)?;
    let Workspace {
        colour: bands,
        scratch,
        grey,
        ..
    } = workspace;
    if scratch.len() < previous_len {
        scratch
            .try_reserve_exact(previous_len - scratch.len())
            .map_err(|_| PreviewError::TooLarge)?;
        scratch.resize(previous_len, Stored(0.0));
    }
    let mut rows = ColourRows {
        held,
        recipe,
        window: &window,
        columns,
        current_row: u32::MAX,
        previous_row: u32::MAX,
        primed: false,
        bands,
        previous: scratch,
    };
    let row_len = usize::try_from(display.target[0])
        .ok()
        .and_then(|columns| columns.checked_mul(3))
        .ok_or(PreviewError::TooLarge)?;
    for (dy, row) in grey.chunks_exact_mut(row_len).enumerate() {
        for (dx, slot) in row.chunks_exact_mut(3).enumerate() {
            let (sx, sy) = grid.corner_origin(
                u32::try_from(dx).unwrap_or(0),
                u32::try_from(dy).unwrap_or(0),
            );
            let bytes = match display.mode {
                Interpolation::Nearest => {
                    match (texel_of(sx, held.width), texel_of(sy, held.height)) {
                        (Some(column), Some(row)) => {
                            match colour_corner(held, mask, &grid, &mut rows, column, row)? {
                                Some(value) => [
                                    byte_from_channel(value.r),
                                    byte_from_channel(value.g),
                                    byte_from_channel(value.b),
                                ],
                                None => [0, 0, 0],
                            }
                        }
                        // No texel reads there, so the pixel draws opaque
                        // black, AC4.
                        (None, _) | (_, None) => [0, 0, 0],
                    }
                }
                Interpolation::Linear => {
                    let x = f32_from_f64(sx - 0.5);
                    let y = f32_from_f64(sy - 0.5);
                    // A row provider's refusal lands here and turns into the
                    // route's own named refusal below. The kernel's own
                    // `Outside` is the only error that draws black.
                    let mut failed: Option<PreviewError> = None;
                    let mut blend = |channel: usize| {
                        blend_points(held.width, held.height, x, y, |column, row| {
                            match colour_corner(held, mask, &grid, &mut rows, column, row) {
                                Ok(Some(value)) => Some(match channel {
                                    0 => value.r,
                                    1 => value.g,
                                    _ => value.b,
                                }),
                                Ok(None) => None,
                                Err(error) => {
                                    if failed.is_none() {
                                        failed = Some(error);
                                    }
                                    None
                                }
                            }
                        })
                    };
                    let blended = (blend(0), blend(1), blend(2));
                    if let Some(error) = failed {
                        return Err(error);
                    }
                    match blended {
                        (Ok(r), Ok(g), Ok(b)) => [
                            byte_from_channel(r),
                            byte_from_channel(g),
                            byte_from_channel(b),
                        ],
                        // A footprint that leaves the image draws opaque
                        // black and is never clamped, AC4.
                        _ => [0, 0, 0],
                    }
                }
            };
            slot.copy_from_slice(&bytes);
        }
    }
    finish_preview_with(
        held,
        request,
        std::mem::take(grey),
        RenderedWindow {
            center,
            width,
            function: VoiFunction::Linear,
            auto: crate::preview::AutoSource::None,
            index: None,
            count: 0,
        },
        3,
        packed.palette_fallback,
        packed.icc.present(),
        display.target,
        reported_mask_outcome(&resolved, &request),
    )
}

/// The display value one colour corner contributes.
///
/// A masked corner contributes its mask display bytes as floats, never
/// windowed, inverted or colormapped. Otherwise the bounded row cache
/// supplies the stage-4 values this row's window already ran on. A row
/// mapping failure is the caller's named refusal, never a black corner.
///
/// # Errors
///
/// [`PreviewError`] when the row's mapping or its windowed value cannot be
/// read, the same refusals the source-size colour draw gives.
fn colour_corner(
    held: &HeldFrame,
    mask: Option<&DisplayMask>,
    grid: &DisplayGrid,
    rows: &mut ColourRows<'_>,
    column: u32,
    row: u32,
) -> Result<Option<Rgb>, PreviewError> {
    if let Some(mask) = mask
        && let Some(index) = grid.pixel_index(column, row)
        && let Ok(pixel) = u32::try_from(index)
        && let Ok(Some(hit)) = held
            .mask
            .as_ref()
            .map(|resolved| resolved.as_ref().and_then(|mask| mask.hit(pixel)))
    {
        let Some(bytes) = mask.bytes(hit) else {
            // A mask hit always has display bytes, the invariant
            // `display_mask` states: `overlay: Some` for the only mask a hit
            // can come from, and a shutter hit falls back to those bytes.
            // The source-size post-pass refuses the impossible empty case
            // `decode`, so this display draw refuses the same name instead
            // of drawing black.
            return Err(PreviewError::Decode);
        };
        return Ok(Some(Rgb {
            r: f32::from(bytes[0]),
            g: f32::from(bytes[1]),
            b: f32::from(bytes[2]),
        }));
    }
    rows.value(column, row).map(Some)
}

/// Two bounded source rows for one colour display draw.
///
/// The current row lives in the colour scratch's own `rgb` band and the
/// previous row in the workspace's scratch as three `Stored` slots per
/// pixel. Target rows scan downward, so the two rows a linear footprint
/// needs slide forward and each source row maps at most once per target row
/// it serves.
struct ColourRows<'a> {
    held: &'a HeldFrame,
    recipe: &'a ColourRecipe,
    window: &'a ColourWindow,
    columns: usize,
    current_row: u32,
    previous_row: u32,
    primed: bool,
    /// The current row's stage-4 values, already windowed.
    bands: &'a mut crate::colour::ColourScratch,
    /// The previous row's windowed values, three `Stored` slots per pixel.
    previous: &'a mut Vec<Stored>,
}

impl ColourRows<'_> {
    /// Map one source row, windowing it once, unless a cached row already
    /// holds it.
    ///
    /// The source-size colour draw admits only rows whose stored samples
    /// enter stage 4 as display bytes, so this row cache runs the same
    /// predicate on every row it maps and refuses under the same name
    /// instead of windowing values that draw could not admit.
    fn ensure_row(&mut self, row: u32) -> Result<(), PreviewError> {
        if self.primed && (row == self.current_row || row == self.previous_row) {
            return Ok(());
        }
        if self.primed {
            for (value, slots) in self
                .bands
                .rgb
                .iter()
                .take(self.columns)
                .zip(self.previous.chunks_exact_mut(3))
            {
                if let [red, green, blue] = slots {
                    *red = Stored(value.r);
                    *green = Stored(value.g);
                    *blue = Stored(value.b);
                }
            }
            self.previous_row = self.current_row;
        }
        colour::map_band(self.held, self.recipe, row, 1, self.bands)?;
        let ColourRecipe::Packed(packed) = self.recipe else {
            return Err(PreviewError::InterpolationSource);
        };
        if !stored_colour_is_a_display_byte(&packed.transform, &self.bands.stored) {
            return Err(PreviewError::ColourUnavailable(
                ColourUnavailableReason::Space,
            ));
        }
        let row_pixels = self
            .bands
            .rgb
            .get_mut(..self.columns)
            .ok_or(PreviewError::Decode)?;
        self.window.apply_in_place(row_pixels);
        self.current_row = row;
        self.primed = true;
        Ok(())
    }

    /// The windowed stage-4 value of one texel of either cached row.
    fn value(&mut self, column: u32, row: u32) -> Result<Rgb, PreviewError> {
        self.ensure_row(row)?;
        let index = usize::try_from(column).map_err(|_| PreviewError::Point)?;
        if self.primed && row == self.previous_row {
            let base = index.checked_mul(3).ok_or(PreviewError::Point)?;
            let slots = self
                .previous
                .get(base..base + 3)
                .ok_or(PreviewError::Point)?;
            if let [red, green, blue] = slots {
                return Ok(Rgb {
                    r: red.0,
                    g: green.0,
                    b: blue.0,
                });
            }
            Err(PreviewError::Point)
        } else {
            self.bands
                .rgb
                .get(index)
                .copied()
                .ok_or(PreviewError::Point)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::{HeldPixels, decode_held, preview_frame, render_held};
    use ocelli_pixel::VoiFunction;

    /// A decoded 2x2 monochrome frame whose stored samples no longer cover
    /// the extent C.7.6.3 declares. Truncated one byte short, so the last
    /// texel's read fails while every earlier texel still reads.
    fn short_source() -> Result<HeldFrame, String> {
        let mut native = Vec::new();
        let mut samples = Vec::new();
        let mut held = decode_held(
            &ac1_source(),
            0,
            &mut native,
            &mut samples,
            &mut |_| {},
            &mut |_, _| Vec::new(),
        )
        .map_err(|error| format!("the frame was refused: {}", error.code()))?;
        if let HeldPixels::Packed(packed) = &mut held.pixels {
            packed.samples.truncate(7);
        }
        Ok(held)
    }

    /// A decoded 2x2 RGB frame whose stored samples no longer cover the
    /// extent C.7.6.3 declares, the colour twin of [`short_source`]. Native
    /// RGB stores three packed samples per pixel, so 12 bytes cover 2x2,
    /// truncated to 11. Row 0's six bytes still read and row 1's read fails
    /// one byte short.
    fn short_colour_source() -> Result<HeldFrame, String> {
        let mut native = Vec::new();
        let mut samples = Vec::new();
        let mut held = decode_held(
            &part10(colour_body(
                2,
                2,
                &[0, 100, 200, 50, 150, 250, 10, 110, 210, 60, 160, 250],
                None,
            )),
            0,
            &mut native,
            &mut samples,
            &mut |_| {},
            &mut |_, _| Vec::new(),
        )
        .map_err(|error| format!("the frame was refused: {}", error.code()))?;
        if let HeldPixels::Packed(packed) = &mut held.pixels {
            packed.samples.truncate(11);
        }
        Ok(held)
    }

    /// A UI value padded to an even length with the NUL, PS3.5 6.2.
    fn ui(text: &[u8]) -> Vec<u8> {
        let mut value = text.to_vec();
        if value.len() % 2 == 1 {
            value.push(0);
        }
        value
    }

    /// One explicit VR little endian element.
    fn element(group: u16, number: u16, vr: &[u8; 2], value: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&group.to_le_bytes());
        out.extend_from_slice(&number.to_le_bytes());
        out.extend_from_slice(vr);
        if matches!(vr, b"SQ" | b"OW" | b"OB") {
            out.extend_from_slice(&[0, 0]);
            out.extend_from_slice(&u32::try_from(value.len()).unwrap_or(0).to_le_bytes());
        } else {
            out.extend_from_slice(&u16::try_from(value.len()).unwrap_or(0).to_le_bytes());
        }
        out.extend_from_slice(value);
        out
    }

    /// Text padded to an even length, PS3.5 6.2.
    fn padded(text: &str) -> Vec<u8> {
        let mut bytes = text.as_bytes().to_vec();
        if bytes.len() % 2 == 1 {
            bytes.push(b' ');
        }
        bytes
    }

    /// A Part 10 wrapper with the explicit VR little endian transfer syntax,
    /// naming the media storage SOP class and instance as the route's own
    /// builders do.
    fn part10(data: Vec<u8>) -> Vec<u8> {
        let mut meta = Vec::new();
        meta.extend(element(0x0002, 0x0001, b"OB", &[0, 1]));
        meta.extend(element(
            0x0002,
            0x0002,
            b"UI",
            &ui(b"1.2.840.10008.5.1.4.1.1.2"),
        ));
        meta.extend(element(0x0002, 0x0003, b"UI", &ui(b"2.25.1")));
        meta.extend(element(0x0002, 0x0010, b"UI", &ui(b"1.2.840.10008.1.2.1")));
        meta.extend(element(0x0002, 0x0012, b"UI", &ui(b"2.25.2")));
        let mut bytes = vec![0_u8; 128];
        bytes.extend_from_slice(b"DICM");
        bytes.extend(element(
            0x0002,
            0x0000,
            b"UL",
            &u32::try_from(meta.len()).unwrap_or(0).to_le_bytes(),
        ));
        bytes.extend(meta);
        bytes.extend(data);
        bytes
    }

    /// A MONOCHROME2 CT data set of `columns` by `rows`, 16-bit unsigned,
    /// with rescale 1 and 0 and no window of its own, storing `stored` row
    /// major. `early` carries elements of a group below 0028, such as the
    /// shutter's 0018 group, and `late` carries elements of a group above
    /// 0028, such as an overlay's 6000 group, so the tags stay in ascending
    /// order. Unwrapped, so a caller can wrap it with [`part10`].
    fn mono_body(columns: u32, rows: u32, stored: &[i32], early: &[u8], late: &[u8]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend(element(
            0x0008,
            0x0016,
            b"UI",
            &ui(b"1.2.840.10008.5.1.4.1.1.2"),
        ));
        data.extend_from_slice(early);
        data.extend(element(0x0008, 0x0060, b"CS", &padded("CT")));
        data.extend(element(0x0028, 0x0002, b"US", &1_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0004, b"CS", &padded("MONOCHROME2")));
        data.extend(element(
            0x0028,
            0x0010,
            b"US",
            &u16::try_from(rows).unwrap_or(0).to_le_bytes(),
        ));
        data.extend(element(
            0x0028,
            0x0011,
            b"US",
            &u16::try_from(columns).unwrap_or(0).to_le_bytes(),
        ));
        data.extend(element(0x0028, 0x0100, b"US", &16_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0101, b"US", &16_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0102, b"US", &15_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0103, b"US", &0_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x1052, b"DS", &padded("0")));
        data.extend(element(0x0028, 0x1053, b"DS", &padded("1")));
        data.extend_from_slice(late);
        let mut pixels = Vec::new();
        for value in stored {
            pixels.extend_from_slice(&u16::try_from(*value).unwrap_or(0).to_le_bytes());
        }
        data.extend(element(0x7FE0, 0x0010, b"OW", &pixels));
        data
    }

    /// A wrapped [`mono_body`].
    fn mono_stored(columns: u32, rows: u32, stored: &[i32]) -> Vec<u8> {
        part10(mono_body(columns, rows, stored, &[], &[]))
    }

    /// A [`mono_body`] with 32-bit allocated and stored samples. A stored
    /// width above 16 has no stored-sample table, so the preview keeps its
    /// per-sample loop, which is the draw that sizes the workspace's mono
    /// scratch to one `Stored` per sample.
    fn mono_body32(columns: u32, rows: u32, stored: &[u32]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend(element(
            0x0008,
            0x0016,
            b"UI",
            &ui(b"1.2.840.10008.5.1.4.1.1.2"),
        ));
        data.extend(element(0x0008, 0x0060, b"CS", &padded("CT")));
        data.extend(element(0x0028, 0x0002, b"US", &1_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0004, b"CS", &padded("MONOCHROME2")));
        data.extend(element(
            0x0028,
            0x0010,
            b"US",
            &u16::try_from(rows).unwrap_or(0).to_le_bytes(),
        ));
        data.extend(element(
            0x0028,
            0x0011,
            b"US",
            &u16::try_from(columns).unwrap_or(0).to_le_bytes(),
        ));
        data.extend(element(0x0028, 0x0100, b"US", &32_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0101, b"US", &32_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0102, b"US", &31_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0103, b"US", &0_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x1052, b"DS", &padded("0")));
        data.extend(element(0x0028, 0x1053, b"DS", &padded("1")));
        let mut pixels = Vec::new();
        for value in stored {
            pixels.extend_from_slice(&value.to_le_bytes());
        }
        data.extend(element(0x7FE0, 0x0010, b"OW", &pixels));
        data
    }

    /// A native RGB data set, PS3.3 C.7.6.3.1.3, `rows` by `columns`,
    /// 8-bit, planar configuration 0, one triple per pixel, no palette,
    /// storing `pixels` row major. `profile`, when present, rides in ICC
    /// Profile (0028,2000), PS3.3 C.11.15. Unwrapped, so a caller can wrap
    /// it with [`part10`].
    fn colour_body(rows: u32, columns: u32, pixels: &[u8], profile: Option<&[u8]>) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend(element(
            0x0008,
            0x0016,
            b"UI",
            &ui(b"1.2.840.10008.5.1.4.1.1.7"),
        ));
        data.extend(element(0x0028, 0x0002, b"US", &3_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0004, b"CS", &padded("RGB")));
        data.extend(element(0x0028, 0x0006, b"US", &0_u16.to_le_bytes()));
        data.extend(element(
            0x0028,
            0x0010,
            b"US",
            &u16::try_from(rows).unwrap_or(0).to_le_bytes(),
        ));
        data.extend(element(
            0x0028,
            0x0011,
            b"US",
            &u16::try_from(columns).unwrap_or(0).to_le_bytes(),
        ));
        data.extend(element(0x0028, 0x0100, b"US", &8_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0101, b"US", &8_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0102, b"US", &7_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0103, b"US", &0_u16.to_le_bytes()));
        if let Some(profile) = profile {
            data.extend(element(0x0028, 0x2000, b"OB", profile));
        }
        let mut value = pixels.to_vec();
        if value.len() % 2 == 1 {
            value.push(0);
        }
        data.extend(element(0x7FE0, 0x0010, b"OB", &value));
        data
    }

    /// The entries of one Palette Colour Lookup Table Data (0028,120x) as
    /// 16-bit words, the OW form PS3.3 C.7.6.3.1.5 gives a descriptor above
    /// 8 bits.
    fn lut_words(entries: &[u16]) -> Vec<u8> {
        entries
            .iter()
            .flat_map(|entry| entry.to_le_bytes())
            .collect()
    }

    /// A PALETTE COLOR data set, PS3.3 C.7.6.3.1.5 and C.7.9, `rows` by
    /// `columns`, 8-bit stored indices, one Palette Colour Lookup Table
    /// Descriptor (0028,110x) of `entries.len()\0\16` per channel and one
    /// 16-bit entry table (0028,120x) per channel, holding the same
    /// `entries` for red, green and blue. Unwrapped, so a caller can wrap it
    /// with [`part10`].
    fn palette_body(rows: u32, columns: u32, indices: &[u8], entries: &[u16]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend(element(
            0x0008,
            0x0016,
            b"UI",
            &ui(b"1.2.840.10008.5.1.4.1.1.7"),
        ));
        data.extend(element(0x0028, 0x0002, b"US", &1_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0004, b"CS", &padded("PALETTE COLOR")));
        data.extend(element(0x0028, 0x0006, b"US", &0_u16.to_le_bytes()));
        data.extend(element(
            0x0028,
            0x0010,
            b"US",
            &u16::try_from(rows).unwrap_or(0).to_le_bytes(),
        ));
        data.extend(element(
            0x0028,
            0x0011,
            b"US",
            &u16::try_from(columns).unwrap_or(0).to_le_bytes(),
        ));
        data.extend(element(0x0028, 0x0100, b"US", &8_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0101, b"US", &8_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0102, b"US", &7_u16.to_le_bytes()));
        data.extend(element(0x0028, 0x0103, b"US", &0_u16.to_le_bytes()));
        let mut descriptor = Vec::new();
        descriptor.extend(u16::try_from(entries.len()).unwrap_or(0).to_le_bytes());
        descriptor.extend(0_u16.to_le_bytes());
        descriptor.extend(16_u16.to_le_bytes());
        for tag in [(0x0028, 0x1101), (0x0028, 0x1102), (0x0028, 0x1103)] {
            data.extend(element(tag.0, tag.1, b"US", &descriptor));
        }
        for tag in [(0x0028, 0x1201), (0x0028, 0x1202), (0x0028, 0x1203)] {
            data.extend(element(tag.0, tag.1, b"OW", &lut_words(entries)));
        }
        let mut value = indices.to_vec();
        if value.len() % 2 == 1 {
            value.push(0);
        }
        data.extend(element(0x7FE0, 0x0010, b"OW", &value));
        data
    }

    /// The AC1 overlay group, PS3.3 C.9.2: group 6000, `columns` by `rows`,
    /// origin `1\1`, one meaningful byte plus the even-length pad, so the
    /// overlay's first image pixel draws.
    fn overlay_first_pixel(columns: u16, rows: u16) -> Vec<u8> {
        let mut origin = Vec::new();
        origin.extend_from_slice(&1_i16.to_le_bytes());
        origin.extend_from_slice(&1_i16.to_le_bytes());
        let mut data = Vec::new();
        data.extend(element(0x6000, 0x0010, b"US", &rows.to_le_bytes()));
        data.extend(element(0x6000, 0x0011, b"US", &columns.to_le_bytes()));
        data.extend(element(0x6000, 0x0040, b"CS", &padded("G")));
        data.extend(element(0x6000, 0x0050, b"SS", &origin));
        data.extend(element(0x6000, 0x0100, b"US", &1_u16.to_le_bytes()));
        data.extend(element(0x6000, 0x0102, b"US", &0_u16.to_le_bytes()));
        data.extend(element(0x6000, 0x3000, b"OB", &[0x01, 0x00]));
        data
    }

    /// A rectangular shutter whose aperture is 1-based column 2 only, PS3.3
    /// C.7.6.11, so 1-based column 1, image pixel 0, lies outside it and
    /// hides, with `presentation` as the Shutter Presentation Value.
    fn shutter_first_column(presentation: u16) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend(element(0x0018, 0x1600, b"CS", &padded("RECTANGULAR")));
        data.extend(element(0x0018, 0x1602, b"IS", &padded("2")));
        data.extend(element(0x0018, 0x1604, b"IS", &padded("2")));
        data.extend(element(0x0018, 0x1606, b"IS", &padded("1")));
        data.extend(element(0x0018, 0x1608, b"IS", &padded("1")));
        data.extend(element(0x0018, 0x1622, b"US", &presentation.to_le_bytes()));
        data
    }

    fn request(center: f32, width: f32, function: VoiFunction, invert: bool) -> FrameRequest {
        FrameRequest {
            window_center: Some(center),
            window_width: Some(width),
            window_function: Some(function),
            invert,
            ..FrameRequest::default()
        }
    }

    fn display_request(
        mode: Interpolation,
        width: u32,
        height: u32,
    ) -> Result<DisplayRequest, String> {
        DisplayRequest::new(mode.mode(), width, height)
            .map_err(|_| "the display request was not valid".to_owned())
    }

    fn render(
        file: &[u8],
        request: FrameRequest,
        mode: Interpolation,
        target: [u32; 2],
    ) -> Result<DisplayPreview, PreviewError> {
        let mut native = Vec::new();
        let mut samples = Vec::new();
        let held = decode_held(
            file,
            request.frame,
            &mut native,
            &mut samples,
            &mut |_| {},
            &mut |_, _| Vec::new(),
        )?;
        let mut workspace = Workspace::default();
        let display =
            display_request(mode, target[0], target[1]).map_err(|_| PreviewError::Window)?;
        render_display_held(&held, request, display, &mut workspace)
    }

    /// AC1 and AC2's source: stored `[[0, 100], [200, 255]]`, rescale 1/0.
    fn ac1_source() -> Vec<u8> {
        mono_stored(2, 2, &[0, 100, 200, 255])
    }

    /// AC1, PS3.3 C.11.2.1.3.2. LINEAR_EXACT centre 127.5 width 255 over
    /// rescale 1/0 maps stored 0 to 0 by the ymin branch, stored 100 to
    /// ((100 - 127.5) / 255 + 0.5) * 255 = 100, stored 200 to 200 and
    /// stored 255 to 255. A 1x1 target's centre is the corner-origin
    /// coordinate (1.0, 1.0). Linear reads the centre-origin point (0.5,
    /// 0.5) and blends the four final display floats:
    /// 0.25 * (0 + 100 + 200 + 255) = 138.75, which quantizes once to 139.
    /// A blend of pre-rounded bytes gives the same 139 here, so this row
    /// pins the value and AC1's separate rows pin the order.
    #[test]
    fn the_display_linear_blends_final_display_floats() -> Result<(), String> {
        let file = ac1_source();
        let drawn = render(
            &file,
            request(127.5, 255.0, VoiFunction::LinearExact, false),
            Interpolation::Linear,
            [1, 1],
        )
        .map_err(|_| "the display draw was refused".to_owned())?;
        assert_eq!(drawn.preview.width, 1);
        assert_eq!(drawn.preview.height, 1);
        assert_eq!(drawn.preview.grey, vec![139]);
        assert_eq!(drawn.source, [2, 2]);
        Ok(())
    }

    /// AC1's Nearest half, PS3.3 C.11.2.1.2. The same 1x1 target passes the
    /// corner-origin coordinate (1.0, 1.0) to `texel_of`, which reads texel
    /// (1, 1), stored 255, display 255.
    #[test]
    fn the_display_nearest_reads_the_texel_of_the_corner_origin_point() -> Result<(), String> {
        let file = ac1_source();
        let drawn = render(
            &file,
            request(127.5, 255.0, VoiFunction::LinearExact, false),
            Interpolation::Nearest,
            [1, 1],
        )
        .map_err(|_| "the display draw was refused".to_owned())?;
        assert_eq!(drawn.preview.grey, vec![255]);
        Ok(())
    }

    /// AC2, PS3.3 C.11.2.1.3.2 with F-194's weights. Target 4x4, pixel
    /// (1, 2): the corner-origin coordinate is (0.75, 1.25), the
    /// centre-origin point (0.25, 0.75), and the weights are 0.1875, 0.0625,
    /// 0.5625, 0.1875. The final display floats blend to
    /// 0.1875 * 0 + 0.0625 * 100 + 0.5625 * 200 + 0.1875 * 255 = 166.5625,
    /// which quantizes once to 167. A centre-only test would hide an axis
    /// swap, so the transposed source `[[0, 200], [100, 255]]` at the same
    /// pixel gives 116.5625, byte 117.
    #[test]
    fn the_display_linear_weights_follow_the_index_not_the_axes() -> Result<(), String> {
        let file = ac1_source();
        let drawn = render(
            &file,
            request(127.5, 255.0, VoiFunction::LinearExact, false),
            Interpolation::Linear,
            [4, 4],
        )
        .map_err(|_| "the display draw was refused".to_owned())?;
        assert_eq!(drawn.preview.grey.get(2 * 4 + 1).copied(), Some(167));
        let transposed = mono_stored(2, 2, &[0, 200, 100, 255]);
        let drawn = render(
            &transposed,
            request(127.5, 255.0, VoiFunction::LinearExact, false),
            Interpolation::Linear,
            [4, 4],
        )
        .map_err(|_| "the transposed display draw was refused".to_owned())?;
        assert_eq!(drawn.preview.grey.get(2 * 4 + 1).copied(), Some(117));
        Ok(())
    }

    /// The lead amendment's replacement fixture, PS3.3 C.11.2.1.2. Stored
    /// `[[0, 3], [2, 4]]`, rescale 1/0, LINEAR centre 2.75 width 4, output
    /// 0..255, Grey, no invert and no mask. C.11.2.1.2 gives c' = 2.25, w' =
    /// 3, lower 0.75 and upper 3.75, so the corner display floats are f(0) =
    /// 0 by the ymin branch, f(3) = 191.25, f(2) = 106.25 and f(4) = 255 by
    /// the ymax branch. At target 4x4 pixel (1, 2) the AC2 weights give the
    /// correct window-then-blend order 0.0625 * 191.25 + 0.5625 * 106.25 +
    /// 0.1875 * 255 = 3825/32 = 119.53125, byte 120. Blending the
    /// corner-rounded bytes 0, 191, 106, 255 first gives 119.375, byte 119.
    /// Blending the stored values first gives 33/16, windowed 111.5625, byte
    /// 112. Nearest at that point selects stored 2, display 106.25, byte
    /// 106. This row pins the tree's own operation order: an implementation
    /// that rounds a corner early draws 119, and one that blends stored
    /// values first draws 112.
    #[test]
    fn the_window_runs_before_the_blend_and_the_byte_rounds_once() -> Result<(), String> {
        let file = mono_stored(2, 2, &[0, 3, 2, 4]);
        let drawn = render(
            &file,
            request(2.75, 4.0, VoiFunction::Linear, false),
            Interpolation::Linear,
            [4, 4],
        )
        .map_err(|_| "the display draw was refused".to_owned())?;
        assert_eq!(drawn.preview.grey.get(2 * 4 + 1).copied(), Some(120));
        let drawn = render(
            &file,
            request(2.75, 4.0, VoiFunction::Linear, false),
            Interpolation::Nearest,
            [4, 4],
        )
        .map_err(|_| "the Nearest draw was refused".to_owned())?;
        assert_eq!(drawn.preview.grey.get(2 * 4 + 1).copied(), Some(106));
        Ok(())
    }

    /// AC12's original invert control, PS3.3 C.11.2.1.3.2, the centre 64
    /// row. The coordinator fixture correction of 2026-11-24, section
    /// "Coordinator fixture correction, 2026-11-24, slice A review pass 1"
    /// in `.claude/plans/F-246-design.md`, replaces AC12's control with the
    /// stored 100 row at LINEAR_EXACT centre 100 width 255 that the next
    /// test pins, because no binary32 evaluation of this window reaches the
    /// centre 64 row's exact rational 63.5. This row stays as a pinned
    /// value, not a discriminator: LINEAR_EXACT centre 64 width 255 maps
    /// stored 0 to 63.499996 in binary32, Legacy Nearest draws
    /// floor(63.999996) = 63 and inverts to 192, and Linear inverts the
    /// float first and draws 192 too, so both declared orders agree here.
    /// F-247's AC21 is unchanged. The correction changes no tolerance or
    /// feature policy.
    #[test]
    fn the_linear_invert_applies_to_the_unmasked_float() -> Result<(), String> {
        let file = mono_stored(1, 1, &[0]);
        let linear = render(
            &file,
            request(64.0, 255.0, VoiFunction::LinearExact, true),
            Interpolation::Linear,
            [1, 1],
        )
        .map_err(|_| "the Linear draw was refused".to_owned())?;
        assert_eq!(linear.preview.grey, vec![192]);
        let nearest = render(
            &file,
            request(64.0, 255.0, VoiFunction::LinearExact, true),
            Interpolation::Nearest,
            [1, 1],
        )
        .map_err(|_| "the Nearest draw was refused".to_owned())?;
        assert_eq!(nearest.preview.grey, vec![192]);
        Ok(())
    }

    /// The byte-then-invert rule's own discriminator, PS3.3
    /// C.11.2.1.3.2, the corrected control the coordinator fixture
    /// correction of 2026-11-24 defines in `.claude/plans/F-246-design.md`,
    /// section "Coordinator fixture correction, 2026-11-24, slice A review
    /// pass 1". A stored value equal to the window centre evaluates
    /// exactly: (100 - 100) / 255 = 0, + 0.5 = 0.5, * 255 = 127.5, every
    /// step dyadic in binary32. Nearest rounds the byte first:
    /// `display_index` sends the exact tie 127.5 to 128, and the user
    /// invert gives 127. An implementation that inverted the float first
    /// would draw floor(127.5 + 0.5) = 128. Linear at the same zero
    /// fraction inverts the float first and draws 128, so the two declared
    /// orders visibly differ here.
    #[test]
    fn the_nearest_invert_rounds_the_byte_before_it_inverts() -> Result<(), String> {
        let file = mono_stored(1, 1, &[100]);
        let nearest = render(
            &file,
            request(100.0, 255.0, VoiFunction::LinearExact, true),
            Interpolation::Nearest,
            [1, 1],
        )
        .map_err(|_| "the Nearest draw was refused".to_owned())?;
        assert_eq!(nearest.preview.grey, vec![127]);
        let linear = render(
            &file,
            request(100.0, 255.0, VoiFunction::LinearExact, true),
            Interpolation::Linear,
            [1, 1],
        )
        .map_err(|_| "the Linear draw was refused".to_owned())?;
        assert_eq!(linear.preview.grey, vec![128]);
        Ok(())
    }

    /// AC12's identity fixture with the coordinator's corrected arithmetic,
    /// PS3.3 C.11.2.1.3.2 and C.9.2. Stored 0 and 128, rescale 1/0,
    /// LINEAR_EXACT centre 127.5 width 255, the first pixel hidden by the
    /// overlay. C.11.2.1.3.2 maps stored 0 to 0 and stored 128 to 128 before
    /// quantization. The mask contributes 255, a chosen display value that
    /// is never inverted or colormapped. The blend of the final floats is
    /// 0.5 * 255 + 0.5 * 128 = 191.5, which quantizes once to 192. The
    /// previous centre 128 width 256 would map stored 128 to 127.5 and draw
    /// 191, which this row kills. Nearest selects texel 1 and draws 128.
    #[test]
    fn the_mask_value_blends_before_quantization_and_is_never_inverted() -> Result<(), String> {
        let file = part10(mono_body(2, 1, &[0, 128], &[], &overlay_first_pixel(2, 1)));
        let drawn = render(
            &file,
            request(127.5, 255.0, VoiFunction::LinearExact, false),
            Interpolation::Linear,
            [1, 1],
        )
        .map_err(|_| "the masked display draw was refused".to_owned())?;
        assert_eq!(drawn.preview.grey, vec![192]);
        assert_eq!(drawn.preview.overlay_bits, 1);
        let nearest = render(
            &file,
            request(127.5, 255.0, VoiFunction::LinearExact, false),
            Interpolation::Nearest,
            [1, 1],
        )
        .map_err(|_| "the masked Nearest draw was refused".to_owned())?;
        assert_eq!(nearest.preview.grey, vec![128]);
        Ok(())
    }

    /// AC12's mask-128 variant, PS3.3 C.7.6.11 and C.11.2.1.3.2. Stored 0
    /// twice, LINEAR_EXACT centre 64 width 255, user invert on, the first
    /// pixel hidden by a shutter whose presentation value 0x8000 scales
    /// 32768 * 255 / 65535 = 127.50195 and rounds to 128. The visible float
    /// is 255 - 63.5 = 191.5 and the mask contributes 128 uninverted, so the
    /// blend is 0.5 * 128 + 0.5 * 191.5 = 159.75, byte 160. An
    /// implementation that inverted the mask would blend
    /// 0.5 * 127 + 0.5 * 191.5 = 159.25 and draw 159.
    #[test]
    fn the_invert_never_touches_the_mask_value() -> Result<(), String> {
        let file = part10(mono_body(2, 1, &[0, 0], &shutter_first_column(0x8000), &[]));
        let drawn = render(
            &file,
            request(64.0, 255.0, VoiFunction::LinearExact, true),
            Interpolation::Linear,
            [1, 1],
        )
        .map_err(|_| "the shuttered display draw was refused".to_owned())?;
        assert_eq!(drawn.preview.grey, vec![160]);
        assert_eq!(
            drawn.preview.shutter_state,
            crate::preview::ShutterState::Applied
        );
        let nearest = render(
            &file,
            request(64.0, 255.0, VoiFunction::LinearExact, true),
            Interpolation::Nearest,
            [1, 1],
        )
        .map_err(|_| "the shuttered Nearest draw was refused".to_owned())?;
        // The corner-origin coordinate (1.0, 0.5) reads texel (1, 0), the
        // visible texel. Its display float is 63.499996, the byte rounds to
        // 63 first, and the user invert gives 192. The masked texel 0 never
        // enters a Nearest sample here, which is exactly the difference the
        // blend above pins.
        assert_eq!(nearest.preview.grey, vec![192]);
        Ok(())
    }

    /// AC4, PS3.3 C.11.2.1.3.2 with F-194's unclamped footprint. A linear
    /// footprint that leaves the image draws opaque black and is never
    /// clamped. At target 4x4 the last column's corner-origin coordinate is
    /// 1.75, the centre-origin point 1.25, and the column neighbour 2 is
    /// outside the 2-wide image, so every pixel of column 3 draws 0. Nearest
    /// at the same pixels still reads texel (1, 0) in row 0, stored 100,
    /// whose display float 100 draws byte 100.
    #[test]
    fn the_linear_footprint_outside_the_image_draws_opaque_black() -> Result<(), String> {
        let file = ac1_source();
        let drawn = render(
            &file,
            request(127.5, 255.0, VoiFunction::LinearExact, false),
            Interpolation::Linear,
            [4, 4],
        )
        .map_err(|_| "the display draw was refused".to_owned())?;
        for dy in 0..4 {
            assert_eq!(
                drawn.preview.grey.get(dy * 4 + 3).copied(),
                Some(0),
                "column 3, row {dy}"
            );
        }
        let nearest = render(
            &file,
            request(127.5, 255.0, VoiFunction::LinearExact, false),
            Interpolation::Nearest,
            [4, 4],
        )
        .map_err(|_| "the Nearest draw was refused".to_owned())?;
        assert_eq!(nearest.preview.grey.get(3).copied(), Some(100));
        Ok(())
    }

    /// AC10's route floor, PS3.3 C.11.2. A target above MAX_PIXELS refuses
    /// before allocation, and an empty target refuses too.
    #[test]
    fn an_overlarge_or_empty_display_target_refuses() {
        assert_eq!(
            DisplayRequest::new(1, 8_192, 8_193),
            Err(DisplayRequestError::TooLarge)
        );
        assert_eq!(
            DisplayRequest::new(1, 0, 8),
            Err(DisplayRequestError::Extent)
        );
        assert_eq!(DisplayRequest::new(2, 8, 8), Err(DisplayRequestError::Mode));
    }

    /// The source-size preview keeps drawing its own bytes while the
    /// display provider exists, so the two replies share one window
    /// selection. The AC1 source's four texels through `preview_frame`
    /// draw their own display floats quantized per texel, 0, 100, 200, 255.
    #[test]
    fn the_source_size_preview_is_unchanged() -> Result<(), String> {
        let file = ac1_source();
        let preview = preview_frame(
            &file,
            request(127.5, 255.0, VoiFunction::LinearExact, false),
        )
        .map_err(|error| format!("the preview was refused: {error:?}"))?;
        assert_eq!(preview.grey, vec![0, 100, 200, 255]);
        // The overlay fixture's mask also draws in the source-size preview:
        // the hidden first pixel draws the un-inverted mask byte 255.
        let overlay = part10(mono_body(2, 1, &[0, 128], &[], &overlay_first_pixel(2, 1)));
        let masked = preview_frame(&overlay, FrameRequest::default())
            .map_err(|error| format!("the masked preview was refused: {error:?}"))?;
        assert_eq!(masked.overlay_bits, 1, "state {:?}", masked.shutter_state);
        assert_eq!(masked.grey, vec![255, 128]);
        Ok(())
    }

    /// AC5's local RGB row, PS3.3 C.7.6.3.1.3 with D-29's window. Source
    /// 2x1 RGB, one row, pixels [100,30,200] and [10,20,30], request
    /// LINEAR centre 128 width 100. D-29's window is PS3.3 C.11.2.1.2's
    /// LINEAR per channel with c' = 127.5 and w' = 99, so the lower bound
    /// is 78 and the upper 177. The channel display floats are
    /// f(100) = ((100 - 127.5) / 99 + 0.5) * 255 = 56.667 in binary32,
    /// f(10) = 0 by the ymin branch, f(200) = 255 by the ymax branch and
    /// f(30) = 0, f(20) = 0. A 1x1 target's centre-origin point is (0.5,
    /// 0.0), so the weights are 0.5 on texels (0,0) and (1,0). The channel
    /// blends are 0.5 * 56.667 + 0.5 * 0 = 28.333, byte 28, then 0, then
    /// 0.5 * 255 = 127.5, which `byte_from_channel`'s round-ties-even puts
    /// on 128. The window ran once per channel before the blend, so an
    /// implementation that blended raw samples and windowed after would
    /// draw f(55) = 0 on red instead of 28.
    #[test]
    fn the_colour_display_windows_each_channel_before_it_blends() -> Result<(), String> {
        let file = part10(colour_body(1, 2, &[100, 30, 200, 10, 20, 30], None));
        let drawn = render(
            &file,
            request(128.0, 100.0, VoiFunction::Linear, false),
            Interpolation::Linear,
            [1, 1],
        )
        .map_err(|_| "the colour display draw was refused".to_owned())?;
        assert_eq!(drawn.preview.channels, 3);
        assert_eq!(drawn.preview.grey, vec![28, 0, 128]);
        assert_eq!(drawn.source, [2, 1]);
        let nearest = render(
            &file,
            request(128.0, 100.0, VoiFunction::Linear, false),
            Interpolation::Nearest,
            [1, 1],
        )
        .map_err(|_| "the colour Nearest draw was refused".to_owned())?;
        // The corner-origin point (1.0, 0.5) reads texel (1, 0), whose
        // windowed channels are all at the ymin branch, 0.
        assert_eq!(nearest.preview.grey, vec![0, 0, 0]);
        Ok(())
    }

    /// AC5's palette row, PS3.3 C.7.6.3.1.5 and C.7.9 with D-29's window. A
    /// 2x1 PALETTE COLOR frame, 8-bit stored indices 0 and 1, one descriptor
    /// `2\0\16` per channel and entries 0 and 65535 per channel. The declared
    /// 16-bit depth shifts each entry right by 8, F-239's truncating scale,
    /// so the palette's two entries are the display colours black and white.
    /// The initial colour window, centre 128 width 256 with no invert, is
    /// the identity window `ColourWindow::new` returns and skips entirely,
    /// so the palette bytes reach the blend unchanged. A 1x1 target's
    /// centre-origin point is (0.5, 0.0), so the weights are 0.5 on texels
    /// (0, 0) and (1, 0). The correct order looks each stored index up in the
    /// discrete table first, C.7.6.3.1.5's one entry per input, and blends
    /// the display floats: 0.5 * 0 + 0.5 * 255 = 127.5, which
    /// `byte_from_channel`'s round-ties-even puts on 128. An implementation
    /// that interpolated the palette indices before the lookup would blend
    /// them to 0.5, read entry 0, and draw 0. Nearest reads texel (1, 0),
    /// index 1, entry white, and draws 255.
    #[test]
    fn the_palette_display_looks_each_corner_up_before_it_blends() -> Result<(), String> {
        let file = part10(palette_body(1, 2, &[0, 1], &[0, 65535]));
        let drawn = render(
            &file,
            FrameRequest::default(),
            Interpolation::Linear,
            [1, 1],
        )
        .map_err(|_| "the palette display draw was refused".to_owned())?;
        assert_eq!(drawn.preview.channels, 3);
        assert_eq!(drawn.preview.grey, vec![128, 128, 128]);
        assert_eq!(drawn.source, [2, 1]);
        let nearest = render(
            &file,
            FrameRequest::default(),
            Interpolation::Nearest,
            [1, 1],
        )
        .map_err(|_| "the palette Nearest draw was refused".to_owned())?;
        assert_eq!(nearest.preview.grey, vec![255, 255, 255]);
        Ok(())
    }

    /// The committed F-240 synthetic profiles, provenance in
    /// tests/fixtures/ICC-PROVENANCE.md.
    fn swap_profile() -> &'static [u8] {
        include_bytes!("../tests/fixtures/icc_swap.icc")
    }

    fn gamma1_profile() -> &'static [u8] {
        include_bytes!("../tests/fixtures/icc_gamma1.icc")
    }

    /// AC5's ICC row, PS3.3 C.11.15 with the F-240 matrix-and-TRC subset,
    /// three discriminators in one test.
    ///
    /// The swap profile is ICC.1:2022 7.2's matrix/TRC display profile with
    /// an identity curv TRC, gamma 1.0, and the red and green colourants
    /// exchanged. It maps [255, 0, 0] to [0, 255, 0] and [0, 255, 0] to
    /// [255, 0, 0], the F-240 AC rows that Little CMS checked, and the
    /// endpoints are exact because 0 and 255 are the fixed points of any
    /// monotone display encode. The initial colour window, centre 128 width
    /// 256 with no invert, is the identity window `ColourWindow::new`
    /// returns and skips entirely, so a 2x1 target
    /// reads one texel per pixel and draws the single-pass swap, [0, 255, 0]
    /// then [255, 0, 0]. A second application of the same profile returns
    /// the stored bytes unchanged, [255, 0, 0] and [0, 255, 0], the other
    /// two bytes, so this row kills a double ICC pass.
    ///
    /// The same swap frame under the request window centre 128 width 100
    /// with the user invert on pins the window order. D-29 inverts after the
    /// window as 255 - y per channel, so the window and invert together send
    /// 0 to 255 and 255 to 0, and neither is a fixed point. Pixel 0 draws
    /// ICC [0, 255, 0], windowed and inverted [255, 0, 255]. A second window
    /// and invert pass on those bytes draws [0, 255, 0], and a second ICC
    /// pass maps the stored texel back to [255, 0, 0], which windowed and
    /// inverted draws [0, 255, 255]. A second window pass alone is idempotent
    /// at 0 and 255 and draws the correct bytes, so the wrong passes this
    /// row names are the second ICC pass and the second window and invert
    /// pass. Both draw bytes this row refuses.
    ///
    /// The gamma 1.0 profile maps encoded 64 to the display byte 137 through
    /// the initial window, the F-240 AC1 row, here through the display
    /// provider's own map of the same transform. A second ICC pass re-encodes
    /// the already display-encoded value, whose only fixed points are 0 and
    /// 255, so it cannot draw 137 again.
    #[test]
    fn the_icc_display_applies_the_profile_and_the_window_once() -> Result<(), String> {
        let swap = part10(colour_body(
            1,
            2,
            &[255, 0, 0, 0, 255, 0],
            Some(swap_profile()),
        ));
        let drawn = render(
            &swap,
            FrameRequest::default(),
            Interpolation::Linear,
            [2, 1],
        )
        .map_err(|_| "the swap display draw was refused".to_owned())?;
        assert_eq!(drawn.preview.channels, 3);
        let first = drawn
            .preview
            .grey
            .get(0..3)
            .ok_or("the first pixel was missing")?;
        let second = drawn
            .preview
            .grey
            .get(3..6)
            .ok_or("the second pixel was missing")?;
        assert_eq!(first, &[0, 255, 0], "pixel 0");
        assert_eq!(second, &[255, 0, 0], "pixel 1");
        let inverted = request(128.0, 100.0, VoiFunction::Linear, true);
        let drawn = render(&swap, inverted, Interpolation::Linear, [2, 1])
            .map_err(|_| "the inverted swap display draw was refused".to_owned())?;
        let first = drawn
            .preview
            .grey
            .get(0..3)
            .ok_or("the first pixel was missing")?;
        let second = drawn
            .preview
            .grey
            .get(3..6)
            .ok_or("the second pixel was missing")?;
        assert_eq!(first, &[255, 0, 255], "pixel 0");
        assert_eq!(second, &[0, 255, 255], "pixel 1");
        let gamma = part10(colour_body(1, 1, &[64, 64, 64], Some(gamma1_profile())));
        let drawn = render(
            &gamma,
            FrameRequest::default(),
            Interpolation::Linear,
            [1, 1],
        )
        .map_err(|_| "the gamma display draw was refused".to_owned())?;
        assert_eq!(drawn.preview.grey, vec![137, 137, 137]);
        Ok(())
    }

    /// AC5's bounded colour rows, PS3.3 C.7.6.3.1.3 with D-29's window. A
    /// 2x3 RGB source whose rows differ only in red: row 0 stores red 0,
    /// row 1 red 100 and row 2 red 200, with green 30 and blue 200 in every
    /// texel. Through a 2x2 target, target row 0's footprints span source
    /// rows 0 and 1 and target row 1's span rows 1 and 2, so the draw slides
    /// the one-row band cache across all three rows and reads the previous
    /// row through the workspace's three `Stored` slots per pixel.
    ///
    /// D-29's window is LINEAR centre 128 width 100 per channel, c' = 127.5
    /// and w' = 99, bounds 78 to 177. Red f(0) = 0 below the lower bound,
    /// f(100) = ((100 - 127.5) / 99 + 0.5) * 255 = 56.667 in binary32, the
    /// value the AC5 RGB fixture pins, and f(200) = 255 above the upper
    /// bound. At target pixel (1, 1) the centre-origin point is (1.0, 1.75),
    /// so the weights are 0.25 on source row 1 and 0.75 on source row 2:
    /// 0.25 * 56.667 + 0.75 * 255 = 205.41675, byte 205. A draw that read the
    /// current band where the previous row belongs would blend 0.25 * 255 +
    /// 0.75 * 255 = 255, byte 255, and a draw that never slid the cache would
    /// draw row 0's 0 there. Green is below the lower bound everywhere, 0,
    /// and blue above it everywhere, 255.
    #[test]
    fn the_colour_display_slides_its_bounded_rows() -> Result<(), String> {
        let file = part10(colour_body(
            3,
            2,
            &[
                0, 30, 200, 0, 30, 200, 100, 30, 200, 100, 30, 200, 200, 30, 200, 200, 30, 200,
            ],
            None,
        ));
        let drawn = render(
            &file,
            request(128.0, 100.0, VoiFunction::Linear, false),
            Interpolation::Linear,
            [2, 2],
        )
        .map_err(|_| "the colour display draw was refused".to_owned())?;
        assert_eq!(drawn.source, [2, 3]);
        assert_eq!(drawn.preview.grey.len(), 12);
        for (index, red) in [14_u8, 14, 205, 205].iter().enumerate() {
            let pixel = drawn
                .preview
                .grey
                .get(index * 3..index * 3 + 3)
                .ok_or("the pixel was missing")?;
            assert_eq!(pixel, [*red, 0, 255], "pixel {index}");
        }
        Ok(())
    }

    /// An empty target validates to its own refusal, not `window`. The path
    /// is unreachable through `DisplayRequest::new`, which refuses a zero
    /// axis first, so this pins the name a request another path built would
    /// give: the same `interpolation` token the route's own extent refusal
    /// carries.
    #[test]
    fn an_empty_display_target_validates_to_its_own_refusal() {
        let request = DisplayRequest {
            mode: Interpolation::Linear,
            target: [0, 4],
        };
        assert_eq!(request.validate(), Err(PreviewError::DisplayExtent));
        let valid = DisplayRequest {
            mode: Interpolation::Linear,
            target: [4, 4],
        };
        let overlarge = DisplayRequest {
            mode: Interpolation::Linear,
            target: [8_192, 8_193],
        };
        assert_eq!(valid.validate(), Ok(()));
        assert_eq!(overlarge.validate(), Err(PreviewError::TooLarge));
    }

    /// The plan's Ownership section, "largest mono scratch, then widest
    /// colour, then mono", read against the actual `Workspace` capacities.
    /// A monochrome source-size draw of the plan's own N_max frame,
    /// 3000 by 2900, sizes `Workspace.scratch` to one `Stored` per sample.
    /// The widest colour draw the plan's one-row bands admit, its own
    /// 65535-column figure, then borrows that same scratch for its previous
    /// row as three `Stored` slots per pixel, and a monochrome draw follows.
    /// The sequence must leave the scratch at the mono size and add no
    /// retained bytes beyond the existing terms: the previous row's
    /// 3 * 65535 slots fit the existing N_MAX_PIXELS scratch allowance, and
    /// the colour step's own growth is the one-row `ColourScratch` band the
    /// plan already allows.
    #[test]
    fn the_scratch_sequence_stays_within_the_existing_terms() -> Result<(), String> {
        // The plan's inequality, read from the existing constants, decided
        // at compile time.
        const _: () = assert!(3 * 65535_usize <= crate::held::N_MAX_PIXELS);
        let mut workspace = Workspace::default();
        let mono_request = request(127.5, 255.0, VoiFunction::LinearExact, false);
        let stored = vec![0_u32; crate::held::N_MAX_PIXELS];
        let mono = decode_held(
            &part10(mono_body32(3000, 2900, &stored)),
            0,
            &mut Vec::new(),
            &mut Vec::new(),
            &mut |_| {},
            &mut |_, _| Vec::new(),
        )
        .map_err(|error| format!("the mono frame was refused: {}", error.code()))?;
        render_held(
            &mono,
            mono_request,
            &mut workspace.scratch,
            &mut workspace.colour,
            &mut workspace.grey,
        )
        .map_err(|error| format!("the mono draw was refused: {}", error.code()))?;
        let mono_slots = workspace.scratch.capacity();
        let mono_bytes = crate::held::workspace_bytes(&workspace);
        // The widest colour: 65535 columns, two rows, so a 1x1 target's
        // centre-origin point (32767.0, 0.5) reads rows 0 and 1 and the draw
        // copies the previous row into the scratch.
        let row = vec![100_u8; 65535 * 3];
        let mut colour_pixels = row.clone();
        colour_pixels.extend_from_slice(&row);
        let colour = decode_held(
            &part10(colour_body(2, 65535, &colour_pixels, None)),
            0,
            &mut Vec::new(),
            &mut Vec::new(),
            &mut |_| {},
            &mut |_, _| Vec::new(),
        )
        .map_err(|error| format!("the colour frame was refused: {}", error.code()))?;
        let display = display_request(Interpolation::Linear, 1, 1)
            .map_err(|_| "the display request was not valid".to_owned())?;
        let colour_request = request(128.0, 100.0, VoiFunction::Linear, false);
        render_display_held(&colour, colour_request, display, &mut workspace)
            .map_err(|error| format!("the colour draw was refused: {}", error.code()))?;
        assert_eq!(workspace.scratch.capacity(), mono_slots);
        let after_colour = crate::held::workspace_bytes(&workspace);
        let band_terms = 3 * crate::colour::BAND_PIXELS * size_of::<Stored>()
            + crate::colour::BAND_PIXELS * size_of::<Rgb>();
        if after_colour.saturating_sub(mono_bytes) > band_terms {
            return Err(format!(
                "the colour step grew the workspace by {} bytes, above the band terms",
                after_colour - mono_bytes
            ));
        }
        render_held(
            &mono,
            mono_request,
            &mut workspace.scratch,
            &mut workspace.colour,
            &mut workspace.grey,
        )
        .map_err(|error| format!("the second mono draw was refused: {}", error.code()))?;
        assert_eq!(workspace.scratch.capacity(), mono_slots);
        assert_eq!(crate::held::workspace_bytes(&workspace), after_colour);
        Ok(())
    }

    /// A corner read failure refuses by name, the same name the source-size
    /// preview gives the same frame. PS3.3 C.7.6.3 declares Rows, Columns and
    /// Bits Allocated as the frame's own extent, and C.11.2.1 gives no
    /// invented value for a texel the frame does not store, so a frame whose
    /// stored samples no longer cover that extent has nothing to draw at the
    /// failed texel. The source-size draw refuses it `decode`, so the display
    /// draw on the same frame must refuse `decode` too and never answer a
    /// black image at status 200. The AC1 source truncated one sample short
    /// makes texel (1, 1) fail while every earlier texel still reads.
    #[test]
    fn a_corner_read_failure_refuses_the_display_draw_by_name() -> Result<(), String> {
        let held = short_source()?;
        let mut workspace = Workspace::default();
        let window_request = request(127.5, 255.0, VoiFunction::LinearExact, false);
        let source = render_held(
            &held,
            window_request,
            &mut workspace.scratch,
            &mut workspace.colour,
            &mut workspace.grey,
        );
        match source {
            Ok(preview) => {
                return Err(format!("the source-size preview drew {:?}", preview.grey));
            }
            Err(error) if error.code() == "decode" => {}
            Err(error) => {
                return Err(format!(
                    "the source-size preview refused {}, wanted decode",
                    error.code()
                ));
            }
        }
        for mode in [Interpolation::Nearest, Interpolation::Linear] {
            let display = display_request(mode, 1, 1)
                .map_err(|_| "the display request was not valid".to_owned())?;
            let mut fresh = Workspace::default();
            let drawn = render_display_held(&held, window_request, display, &mut fresh);
            match drawn {
                Ok(preview) => {
                    return Err(format!(
                        "the {mode:?} display draw answered 200 with {:?}",
                        preview.preview.grey
                    ));
                }
                Err(error) if error.code() == "decode" => {}
                Err(error) => {
                    return Err(format!(
                        "the {mode:?} display draw refused {}, wanted decode",
                        error.code()
                    ));
                }
            }
        }
        Ok(())
    }

    /// The colour twin of
    /// [`a_corner_read_failure_refuses_the_display_draw_by_name`], the same
    /// refusal by name on a truncated RGB frame. PS3.3 C.7.6.3 declares
    /// Rows, Columns and Bits Allocated as the frame's own extent, and
    /// C.11.2.1 gives no invented value for a texel the frame does not
    /// store, so a frame whose stored samples no longer cover that extent
    /// has nothing to draw at the failed texel. The source-size draw refuses
    /// it `decode`, so the display draw on the same frame must refuse
    /// `decode` too and never answer a black image at status 200. The RGB
    /// source truncated one byte short makes row 1 fail while row 0 still
    /// reads, so both display modes reach the failure: Nearest's 1x1 target
    /// reads texel (1, 1) and Linear's footprint covers rows 0 and 1.
    #[test]
    fn a_colour_corner_read_failure_refuses_the_display_draw_by_name() -> Result<(), String> {
        let held = short_colour_source()?;
        let mut workspace = Workspace::default();
        let window_request = request(128.0, 100.0, VoiFunction::Linear, false);
        let source = render_held(
            &held,
            window_request,
            &mut workspace.scratch,
            &mut workspace.colour,
            &mut workspace.grey,
        );
        match source {
            Ok(preview) => {
                return Err(format!("the source-size preview drew {:?}", preview.grey));
            }
            Err(error) if error.code() == "decode" => {}
            Err(error) => {
                return Err(format!(
                    "the source-size preview refused {}, wanted decode",
                    error.code()
                ));
            }
        }
        for mode in [Interpolation::Nearest, Interpolation::Linear] {
            let display = display_request(mode, 1, 1)
                .map_err(|_| "the display request was not valid".to_owned())?;
            let mut fresh = Workspace::default();
            let drawn = render_display_held(&held, window_request, display, &mut fresh);
            match drawn {
                Ok(preview) => {
                    return Err(format!(
                        "the {mode:?} display draw answered 200 with {:?}",
                        preview.preview.grey
                    ));
                }
                Err(error) if error.code() == "decode" => {}
                Err(error) => {
                    return Err(format!(
                        "the {mode:?} display draw refused {}, wanted decode",
                        error.code()
                    ));
                }
            }
        }
        Ok(())
    }
}
