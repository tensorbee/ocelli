//! The decode module's 76-byte facts record layout, F-202 and F-300.
//!
//! The record is the decode route's wire to the shell: one fixed-length
//! little-endian block per decoded frame. Its length, its field offsets and
//! its `window_source` codes live here, in a module every build compiles,
//! so `tests/facts_typegen.rs` writes `packages/core/src/facts.generated.ts`
//! from these numbers under the workspace's default features. The decode
//! route writes the record and re-exports the names it already published.
//! Nothing here is arithmetic.

/// The facts record's fixed length. A wire contract with the page, asserted
/// as a literal in the tests beside the offset table.
pub const FACTS_BYTES: usize = 76;

/// The record's `window_source` when the frame's own window pair governs
/// stage 2. `window_index` then names the selected pair.
pub const FILE_WINDOW_SOURCE: u32 = 0;

/// The record's `window_source` for the automatic LINEAR_EXACT window of a
/// pair-less monochrome frame, `ocelli_pixel::auto_window`. A colour frame
/// records it with centre 0 and width 0, because stage 2 does not apply to
/// colour, and the shell reads that zero window as no window.
pub const AUTO_WINDOW_SOURCE: u32 = 1;

/// The record's `window_source` when no window could be formed for a
/// pair-less monochrome frame: neither the rule's computed window nor the
/// range window, F-300, which a frame of equal values cannot form. Carried
/// by name so the page can still apply a series or request window to the
/// transferred samples. The record's centre and width then carry the
/// no-window disposition, centre 0 and width 0.
pub const REFUSED_AUTO_WINDOW_SOURCE: u32 = 2;

/// F-300. The record's `window_source` for the range window, the
/// minimum-to-maximum window over the frame's post-modality values drawn
/// LINEAR_EXACT, `ocelli_pixel::range_window`. Written for a pair-less
/// monochrome frame whose automatic window refuses, and for every pair-less
/// monochrome frame under the decode module's range rule that its PET rule
/// does not window.
pub const RANGE_WINDOW_SOURCE: u32 = 3;

/// F-303. The record's `window_source` for the PET percentile window of a
/// PT monochrome frame, `ocelli_pixel::positive_percentile_window`, drawn
/// LINEAR_EXACT. Written only while the decode module's PET rule is on,
/// and recorded over the frame's own pair.
pub const PERCENTILE_WINDOW_SOURCE: u32 = 4;

/// F-300. The record's `window_source` when the frame's VOI LUT Sequence
/// item governs stage 2, PS3.3 C.11.2. The record then carries no window,
/// centre 0 and width 0, and the item travels as the decode module's VOI
/// LUT wire.
pub const VOI_LUT_WINDOW_SOURCE: u32 = 5;

/// Facts record field offsets, in bytes. The two `u64` fields at 52 and 60
/// are not 8-aligned, which is why the record is written bytewise and never
/// through a `repr(C)` cast.
pub mod offsets {
    /// u32, 0 monochrome, 1 interleaved RGB.
    pub const KIND: usize = 0;
    /// u32 columns.
    pub const COLUMNS: usize = 4;
    /// u32 rows.
    pub const ROWS: usize = 8;
    /// u32 frames in the instance.
    pub const FRAMES: usize = 12;
    /// u32 sample buffer length in bytes.
    pub const SAMPLE_LEN: usize = 16;
    /// f32 window centre.
    pub const WINDOW_CENTER: usize = 20;
    /// f32 window width.
    pub const WINDOW_WIDTH: usize = 24;
    /// u32 VOI LUT function code.
    pub const WINDOW_FN: usize = 28;
    /// u32 MONOCHROME1 inversion, 0 or 1.
    pub const INVERT: usize = 32;
    /// u32 `window_source` code.
    pub const WINDOW_SOURCE: usize = 36;
    /// u32 selected window pair index.
    pub const WINDOW_INDEX: usize = 40;
    /// u32 ICC disposition.
    pub const ICC: usize = 44;
    /// u32 ICC refusal kind.
    pub const ICC_KIND: usize = 48;
    /// u64 content id, unaligned.
    pub const CONTENT: usize = 52;
    /// u64 series id, unaligned.
    pub const SERIES: usize = 60;
    /// u32 parse count of the staged instance.
    pub const PARSE_COUNT: usize = 68;
    /// u32 presentation notice code, F-247.
    pub const RESERVED: usize = 72;
}
