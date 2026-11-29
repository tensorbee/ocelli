//! The presentation mask, PS3.3 C.9.2, C.7.6.11 and C.7.6.15.
//!
//! F-247. One frame's display mask: which source pixels an overlay plane
//! sets and which the display shutter neutralizes, with the display value
//! each draws. The type carries raw values only. Neither this crate nor
//! `ocelli-dicom` quantizes a mask value for display, because the two real
//! consumers, the native preview route and the CPU raster, own the final
//! display encoding through `ocelli-render`'s one helper.
//!
//! The decision function is [`PresentationMask::display_value`]. It is the
//! single decision of which value a source pixel draws: the shutter value
//! wins over the overlay value, because C.7.6.11's own combination rule is
//! to show the least image. [`PresentationMask::hit`] is the same decision
//! as a tag, [`MaskHit::Shutter`] or [`MaskHit::Overlay`], so a consumer
//! that resolved its display bytes once never re-derives the precedence
//! from the value the decision returned. The wire form is the
//! decode-to-render leg of HLD section 24, little endian, and it never
//! reaches the main thread.

use alloc::boxed::Box;
use alloc::vec::Vec;

/// The display value one mask texel draws.
///
/// Raw values only. A consumer resolves the final display bytes once per
/// accepted mask, before any pixel loop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MaskDisplay {
    /// A raw P-Value, `(0018,1622)`'s units, PS3.3 C.7.6.11: `0000H` black
    /// to `FFFFH` white. The consumer scales it into the chain's own
    /// P-value space, `v * 255 / 65535`, and quantizes with its own rule.
    PValue(u16),
    /// Linear sRGB channels, decoded from `(0018,1624)` through PS3.3
    /// C.10.7.1.1 and the landed PCS to sRGB matrix. The consumer clamps,
    /// encodes with the landed IEC 61966-2-1 encode and quantizes.
    LinearRgb([f32; 3]),
}

/// Why a mask could not be built or decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MaskError {
    /// The extent is empty, overflows, or exceeds the wire's pixel bound.
    Extent,
    /// A bit buffer's length disagrees with the declared extent.
    Length,
    /// A wire flags byte or a reserved field bit is not zero.
    Flags,
    /// A display slot names an unknown kind or carries a non-finite channel.
    Display,
}

/// Which of the mask's two rules decided a pixel.
///
/// [`PresentationMask::display_value`] answers with the value and
/// [`PresentationMask::hit`] with the rule, the same one decision, so a
/// consumer never re-derives the shutter-wins precedence by comparing the
/// value it got against the shutter display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskHit {
    /// The shutter neutralizes this pixel and its display resolved,
    /// C.7.6.11.
    Shutter,
    /// An overlay plane sets this pixel, C.9.2.
    Overlay,
}

/// One frame's display mask. PS3.3 C.9.2, C.7.6.11 and C.7.6.15.
///
/// Bits are packed low bit first, row major, indexed by source pixel. The
/// extent is the image's own, so a mask texel indexes the source pixel
/// directly.
#[derive(Debug, Clone, PartialEq)]
pub struct PresentationMask {
    columns: u32,
    rows: u32,
    overlay: Option<Box<[u8]>>,
    shutter: Option<Box<[u8]>>,
    overlay_display: MaskDisplay,
    shutter_display: Option<MaskDisplay>,
}

impl PresentationMask {
    /// Build a mask from its parts.
    ///
    /// A buffer, when present, is exactly `ceil(columns * rows / 8)` bytes.
    /// An absent shutter display is C.7.6.11's undefined case: the caller
    /// sends no shutter bits at all, and [`Self::hides`] is false
    /// everywhere, so an overlay still draws.
    ///
    /// # Errors
    ///
    /// [`MaskError::Extent`] for an empty or overflowing extent or a pixel
    /// count above the wire's bound, [`MaskError::Length`] when a buffer's
    /// length disagrees with the extent, and [`MaskError::Display`] for a
    /// non-finite linear channel.
    pub fn new(
        columns: u32,
        rows: u32,
        overlay: Option<Box<[u8]>>,
        shutter: Option<Box<[u8]>>,
        overlay_display: MaskDisplay,
        shutter_display: Option<MaskDisplay>,
    ) -> Result<Self, MaskError> {
        if columns == 0 || rows == 0 {
            return Err(MaskError::Extent);
        }
        let pixels = Self::pixel_count(columns, rows)?;
        let need = usize::try_from(pixels.div_ceil(8)).unwrap_or(usize::MAX);
        for bits in [&overlay, &shutter].into_iter().flatten() {
            if bits.len() != need {
                return Err(MaskError::Length);
            }
        }
        for display in [Some(overlay_display), shutter_display]
            .into_iter()
            .flatten()
        {
            check_display(&display)?;
        }
        Ok(Self {
            columns,
            rows,
            overlay,
            shutter,
            overlay_display,
            shutter_display,
        })
    }

    /// The checked pixel count, refused above the wire's own bound so an
    /// encode and a decode agree on the largest mask either can carry.
    fn pixel_count(columns: u32, rows: u32) -> Result<u32, MaskError> {
        let pixels = columns.checked_mul(rows).ok_or(MaskError::Extent)?;
        if pixels > u32::MAX / 8 {
            return Err(MaskError::Extent);
        }
        Ok(pixels)
    }

    /// True when any overlay plane sets this source pixel.
    #[must_use]
    pub fn is_overlay_set(&self, pixel: u32) -> bool {
        bit_at(&self.overlay, pixel)
    }

    /// The extent's columns, the image grid the mask is indexed by.
    #[must_use]
    pub const fn columns(&self) -> u32 {
        self.columns
    }

    /// The extent's rows, the image grid the mask is indexed by.
    #[must_use]
    pub const fn rows(&self) -> u32 {
        self.rows
    }

    /// True when the shutter neutralizes this source pixel. False when no
    /// display value resolved, the undefined case of C.7.6.11.
    #[must_use]
    pub fn hides(&self, pixel: u32) -> bool {
        if self.shutter_display.is_none() {
            return false;
        }
        bit_at(&self.shutter, pixel)
    }

    /// The overlay display value, the viewer's chosen colour.
    #[must_use]
    pub const fn overlay_display(&self) -> MaskDisplay {
        self.overlay_display
    }

    /// The shutter display value, or `None` when C.7.6.11's undefined case
    /// holds and no pixel is neutralized.
    #[must_use]
    pub const fn shutter_display(&self) -> Option<MaskDisplay> {
        self.shutter_display
    }

    /// The displayed value for one source pixel, or `None` to draw as
    /// computed. The shutter value wins over the overlay value, because
    /// C.7.6.11's own combination rule is to show the least image.
    #[must_use]
    pub fn display_value(&self, pixel: u32) -> Option<MaskDisplay> {
        self.hit(pixel).and_then(|hit| match hit {
            MaskHit::Shutter => self.shutter_display,
            MaskHit::Overlay => Some(self.overlay_display),
        })
    }

    /// Which of the two rules draws one source pixel, or `None` to draw as
    /// computed. The same decision [`Self::display_value`] makes, as the
    /// tag it resolved from, so a consumer that resolved its display bytes
    /// once per accepted mask never re-derives the precedence by comparing
    /// the value it got against the shutter display.
    #[must_use]
    pub fn hit(&self, pixel: u32) -> Option<MaskHit> {
        if self.hides(pixel) {
            return Some(MaskHit::Shutter);
        }
        if self.is_overlay_set(pixel) {
            return Some(MaskHit::Overlay);
        }
        None
    }

    /// True when no bit buffer is present, so nothing draws from this mask.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.overlay.is_none() && self.shutter.is_none()
    }

    /// The number of overlay bits the mask sets, the union over the planes.
    /// The reply header names this count.
    #[must_use]
    pub fn overlay_set_bits(&self) -> u32 {
        let pixels = Self::pixel_count(self.columns, self.rows).unwrap_or(0);
        let mut count = 0_u32;
        for pixel in 0..pixels {
            if self.is_overlay_set(pixel) {
                count = count.saturating_add(1);
            }
        }
        count
    }

    /// The heap bytes the mask owns: its bit buffers. The struct's own size
    /// rides the carrier's charged bytes.
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        self.overlay.as_ref().map_or(0, |bits| bits.len())
            + self.shutter.as_ref().map_or(0, |bits| bits.len())
    }

    /// The decode-to-render wire form. Little endian. The header is 44
    /// bytes: `u32` columns, rows and flags, then two fixed 16-byte display
    /// slots, each a `u8` kind, a reserved zero `u8`, a `u16` raw P-value
    /// and three `f32` linear channels. Unused fields are zero, and the
    /// zeros are the encoder's duty: the decoder checks an absent slot's
    /// kind and reserved byte but ignores its raw value, so a nonzero raw
    /// value in a slot absent by flags decodes without complaint. The
    /// packed overlay bits and the packed shutter bits follow, each
    /// `ceil(pixels / 8)` when present. An absent display value sends no
    /// shutter bits at all, and on the remote route, after F-202, the
    /// notice rides the facts object.
    pub fn encode(&self, out: &mut Vec<u8>) {
        let overlay_present = u32::from(self.overlay.is_some());
        // An absent display value sends no shutter bits at all, so a
        // shutter buffer without a resolved display encodes as absent and
        // the undefined case never rides the wire.
        let shutter_present = u32::from(self.shutter.is_some() && self.shutter_display.is_some());
        let flags = overlay_present | (shutter_present << 1);
        out.extend_from_slice(&self.columns.to_le_bytes());
        out.extend_from_slice(&self.rows.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        encode_slot(out, self.overlay_display);
        encode_slot(out, self.shutter_display.unwrap_or(MaskDisplay::PValue(0)));
        if let Some(bits) = &self.overlay {
            out.extend_from_slice(bits);
        }
        if shutter_present == 1
            && let Some(bits) = &self.shutter
        {
            out.extend_from_slice(bits);
        }
    }

    /// Decode the wire form [`Self::encode`] writes.
    ///
    /// # Errors
    ///
    /// [`MaskError::Length`] when the length disagrees with the header,
    /// [`MaskError::Flags`] for flags bits above bit 1 or a set reserved
    /// field, [`MaskError::Display`] for an unknown kind or a non-finite
    /// channel, and [`MaskError::Extent`] for an empty, overflowing or
    /// overbound pixel count.
    pub fn decode(bytes: &[u8]) -> Result<Self, MaskError> {
        const HEADER: usize = 44;
        if bytes.len() < HEADER {
            return Err(MaskError::Length);
        }
        let word = |at: usize| -> Result<u32, MaskError> {
            let four = bytes
                .get(at..at + 4)
                .ok_or(MaskError::Length)?
                .try_into()
                .map_err(|_| MaskError::Length)?;
            Ok(u32::from_le_bytes(four))
        };
        let columns = word(0)?;
        let rows = word(4)?;
        let flags = word(8)?;
        if flags & !0b11 != 0 {
            return Err(MaskError::Flags);
        }
        let pixels = Self::pixel_count(columns, rows)?;
        let plane = usize::try_from(pixels.div_ceil(8)).unwrap_or(usize::MAX);
        let overlay_slot = decode_slot(bytes.get(12..28).ok_or(MaskError::Length)?)?;
        let shutter_slot = decode_slot(bytes.get(28..44).ok_or(MaskError::Length)?)?;
        let overlay_present = flags & 0b01 != 0;
        let shutter_present = flags & 0b10 != 0;
        let expected = HEADER
            + if overlay_present { plane } else { 0 }
            + if shutter_present { plane } else { 0 };
        if bytes.len() != expected {
            return Err(MaskError::Length);
        }
        let mut at = HEADER;
        let overlay = if overlay_present {
            let bits = bytes.get(at..at + plane).ok_or(MaskError::Length)?.to_vec();
            at += plane;
            Some(bits.into_boxed_slice())
        } else {
            None
        };
        let shutter = if shutter_present {
            let bits = bytes.get(at..at + plane).ok_or(MaskError::Length)?.to_vec();
            Some(bits.into_boxed_slice())
        } else {
            None
        };
        // A decoded shutter slot exists exactly when its bits do, so the
        // undefined case never rides the wire.
        let shutter_display = if shutter_present {
            Some(shutter_slot)
        } else {
            None
        };
        Self::new(
            columns,
            rows,
            overlay,
            shutter,
            overlay_slot,
            shutter_display,
        )
    }
}

/// A display slot's value checks, shared by the constructor and the decode.
fn check_display(display: &MaskDisplay) -> Result<(), MaskError> {
    if let MaskDisplay::LinearRgb(channels) = display
        && channels.iter().any(|channel| !channel.is_finite())
    {
        return Err(MaskError::Display);
    }
    Ok(())
}

/// One bit buffer's bit, low bit first. Out of range reads clear.
fn bit_at(bits: &Option<Box<[u8]>>, pixel: u32) -> bool {
    let Some(bits) = bits else {
        return false;
    };
    let Some(byte) = bits.get(usize::try_from(pixel / 8).unwrap_or(usize::MAX)) else {
        return false;
    };
    (byte >> (pixel % 8)) & 1 == 1
}

/// One display slot, kind, reserved, raw P-value, then three channels.
fn encode_slot(out: &mut Vec<u8>, display: MaskDisplay) {
    let kind = match display {
        MaskDisplay::PValue(raw) => {
            out.push(0);
            out.push(0);
            out.extend_from_slice(&raw.to_le_bytes());
            [0.0_f32; 3]
        }
        MaskDisplay::LinearRgb(channels) => {
            out.push(1);
            out.push(0);
            out.extend_from_slice(&0_u16.to_le_bytes());
            channels
        }
    };
    for channel in kind {
        out.extend_from_slice(&channel.to_le_bytes());
    }
}

/// The display slot at `at`, sixteen bytes.
fn decode_slot(bytes: &[u8]) -> Result<MaskDisplay, MaskError> {
    let kind = *bytes.first().ok_or(MaskError::Length)?;
    let reserved = *bytes.get(1).ok_or(MaskError::Length)?;
    if reserved != 0 {
        return Err(MaskError::Flags);
    }
    let raw = bytes
        .get(2..4)
        .ok_or(MaskError::Length)?
        .try_into()
        .map_err(|_| MaskError::Length)?;
    let mut channels = [0.0_f32; 3];
    for (index, channel) in channels.iter_mut().enumerate() {
        let four = bytes
            .get(4 + index * 4..8 + index * 4)
            .ok_or(MaskError::Length)?
            .try_into()
            .map_err(|_| MaskError::Length)?;
        *channel = f32::from_le_bytes(four);
    }
    match kind {
        0 => Ok(MaskDisplay::PValue(u16::from_le_bytes(raw))),
        1 => {
            let display = MaskDisplay::LinearRgb(channels);
            check_display(&display)?;
            Ok(display)
        }
        _ => Err(MaskError::Display),
    }
}

#[cfg(test)]
mod tests {
    use super::{MaskDisplay, MaskError, MaskHit, PresentationMask};
    use alloc::vec;
    use alloc::vec::Vec;

    fn flat(columns: u32, rows: u32) -> PresentationMask {
        PresentationMask::new(columns, rows, None, None, MaskDisplay::PValue(255), None)
            .unwrap_or_else(|_| unreachable!("a flat mask builds"))
    }

    /// Overwrite one wire byte the fixture just encoded, asserting the
    /// header carries it. Tests never index, per the workspace lint table.
    fn poke(wire: &mut [u8], at: usize, value: u8) {
        assert!(wire.get(at).is_some(), "the encoded wire has no byte {at}");
        if let Some(slot) = wire.get_mut(at) {
            *slot = value;
        }
    }

    #[test]
    fn an_extent_refuses_empty_and_overbound() {
        assert_eq!(
            PresentationMask::new(0, 4, None, None, MaskDisplay::PValue(255), None),
            Err(MaskError::Extent)
        );
        assert_eq!(
            PresentationMask::new(4, 0, None, None, MaskDisplay::PValue(255), None),
            Err(MaskError::Extent)
        );
        // u32::MAX / 8 is the bound, so pixels * 9 / 8 over it refuses.
        let over = u32::MAX / 8 + 1;
        let rows = 2_u32;
        let columns = over / rows + 1;
        assert!(columns.checked_mul(rows).unwrap_or(0) > u32::MAX / 8);
        assert_eq!(
            PresentationMask::new(columns, rows, None, None, MaskDisplay::PValue(255), None),
            Err(MaskError::Extent)
        );
    }

    #[test]
    fn a_buffer_length_must_match_the_extent() {
        // Four pixels pack into ceil(4/8) = one byte, the layout the plan's
        // wire states, so one byte builds and two bytes disagree.
        assert_eq!(
            PresentationMask::new(
                2,
                2,
                Some(vec![0x01_u8, 0x00].into_boxed_slice()),
                None,
                MaskDisplay::PValue(255),
                None,
            ),
            Err(MaskError::Length)
        );
        assert!(
            PresentationMask::new(
                2,
                2,
                Some(vec![0x01_u8].into_boxed_slice()),
                None,
                MaskDisplay::PValue(255),
                None,
            )
            .is_ok()
        );
    }

    #[test]
    fn a_nonfinite_channel_refuses_as_display() {
        assert_eq!(
            PresentationMask::new(
                1,
                1,
                None,
                None,
                MaskDisplay::LinearRgb([0.0, f32::NAN, 0.0]),
                None,
            ),
            Err(MaskError::Display)
        );
    }

    #[test]
    fn the_shutter_value_wins_over_the_overlay_value() {
        // One pixel, both bits set. PS3.3 C.7.6.11's combination rule shows
        // the least image, so the shutter value answers.
        let mask = PresentationMask::new(
            1,
            1,
            Some(vec![0x01].into_boxed_slice()),
            Some(vec![0x01].into_boxed_slice()),
            MaskDisplay::PValue(255),
            Some(MaskDisplay::PValue(0)),
        )
        .unwrap_or_else(|_| unreachable!("a one pixel mask builds"));
        assert_eq!(mask.display_value(0), Some(MaskDisplay::PValue(0)));
        assert_eq!(mask.hit(0), Some(MaskHit::Shutter));
        assert!(mask.hides(0));
        assert!(mask.is_overlay_set(0));
    }

    #[test]
    fn an_absent_shutter_display_hides_nothing() {
        // C.7.6.11: the neutralization is undefined if the value is absent
        // or empty, so hides is false everywhere and an overlay still draws.
        let mask = PresentationMask::new(
            1,
            1,
            Some(vec![0x01].into_boxed_slice()),
            None,
            MaskDisplay::PValue(255),
            None,
        )
        .unwrap_or_else(|_| unreachable!("a one pixel mask builds"));
        assert!(!mask.hides(0));
        assert_eq!(mask.display_value(0), Some(MaskDisplay::PValue(255)));
        assert_eq!(mask.hit(0), Some(MaskHit::Overlay));
        assert!(!mask.is_empty());
    }

    #[test]
    fn the_wire_round_trips_every_field() {
        // Two by three, one overlay byte and one shutter byte, both kinds
        // of display value.
        let mask = PresentationMask::new(
            2,
            3,
            Some(vec![0b0000_0101].into_boxed_slice()),
            Some(vec![0b0000_0010].into_boxed_slice()),
            MaskDisplay::PValue(0x8000),
            Some(MaskDisplay::LinearRgb([0.25, 0.5, 1.0])),
        )
        .unwrap_or_else(|_| unreachable!("a small mask builds"));
        let mut wire = Vec::new();
        mask.encode(&mut wire);
        // 44 header bytes plus one overlay byte plus one shutter byte.
        assert_eq!(wire.len(), 46);
        let decoded =
            PresentationMask::decode(&wire).unwrap_or_else(|_| unreachable!("the wire decodes"));
        assert_eq!(decoded, mask);
        assert!(decoded.is_overlay_set(0));
        assert!(!decoded.is_overlay_set(1));
        assert!(decoded.is_overlay_set(2));
        assert!(decoded.hides(1));
        assert!(!decoded.hides(0));
    }

    #[test]
    fn the_wire_omits_an_absent_shutter_entirely() {
        let mask = flat(4, 4);
        assert!(mask.is_empty());
        let mut wire = Vec::new();
        mask.encode(&mut wire);
        assert_eq!(wire.len(), 44);
        let decoded = PresentationMask::decode(&wire)
            .unwrap_or_else(|_| unreachable!("the header-only wire decodes"));
        assert_eq!(decoded, mask);
        assert!(decoded.is_empty());
        assert!(!decoded.hides(0));
        assert_eq!(decoded.display_value(0), None);
    }

    #[test]
    fn shutter_bits_without_a_display_encode_as_absent() {
        // The builder never builds this state, but the constructor allows
        // it, so the encode rule is pinned: no display value, no shutter
        // bits, C.7.6.11's undefined case.
        let mask = PresentationMask::new(
            1,
            1,
            None,
            Some(vec![0b0001].into_boxed_slice()),
            MaskDisplay::PValue(255),
            None,
        )
        .unwrap_or_else(|_| unreachable!("a one pixel mask builds"));
        let mut wire = Vec::new();
        mask.encode(&mut wire);
        assert_eq!(wire.len(), 44);
        let decoded =
            PresentationMask::decode(&wire).unwrap_or_else(|_| unreachable!("the wire decodes"));
        assert_eq!(decoded.shutter_display(), None);
        assert!(!decoded.hides(0));
    }

    #[test]
    fn a_flags_byte_above_bit_one_refuses() {
        let mut wire = Vec::new();
        flat(1, 1).encode(&mut wire);
        // Flags sit at byte 8. Bit 2 is reserved.
        poke(&mut wire, 8, 0b100);
        assert_eq!(PresentationMask::decode(&wire), Err(MaskError::Flags));
        poke(&mut wire, 8, 0b1000_0000);
        assert_eq!(PresentationMask::decode(&wire), Err(MaskError::Flags));
    }

    #[test]
    fn a_reserved_slot_byte_refuses_as_flags() {
        let mut wire = Vec::new();
        flat(1, 1).encode(&mut wire);
        // The overlay slot's reserved byte is header byte 13.
        poke(&mut wire, 13, 1);
        assert_eq!(PresentationMask::decode(&wire), Err(MaskError::Flags));
    }

    #[test]
    fn an_unknown_slot_kind_refuses_as_display() {
        let mut wire = Vec::new();
        flat(1, 1).encode(&mut wire);
        poke(&mut wire, 12, 7);
        assert_eq!(PresentationMask::decode(&wire), Err(MaskError::Display));
    }

    #[test]
    fn a_short_wire_refuses_as_length() {
        let mut wire = Vec::new();
        flat(2, 3).encode(&mut wire);
        wire.pop();
        assert_eq!(PresentationMask::decode(&wire), Err(MaskError::Length));
        while wire.len() > 43 {
            wire.pop();
        }
        assert_eq!(PresentationMask::decode(&wire), Err(MaskError::Length));
    }

    #[test]
    fn heap_bytes_counts_the_bit_buffers_only() {
        let flat_mask = flat(4, 4);
        assert_eq!(flat_mask.heap_bytes(), 0);
        let mask = PresentationMask::new(
            4,
            4,
            Some(vec![0_u8; 2].into_boxed_slice()),
            Some(vec![0_u8; 2].into_boxed_slice()),
            MaskDisplay::PValue(255),
            Some(MaskDisplay::PValue(128)),
        )
        .unwrap_or_else(|_| unreachable!("a small mask builds"));
        assert_eq!(mask.heap_bytes(), 4);
        assert_eq!(mask.overlay_set_bits(), 0);
    }

    #[test]
    fn overlay_set_bits_counts_the_union() {
        // Two by two, bits at pixels 0 and 3.
        let mask = PresentationMask::new(
            2,
            2,
            Some(vec![0b1001].into_boxed_slice()),
            None,
            MaskDisplay::PValue(255),
            None,
        )
        .unwrap_or_else(|_| unreachable!("a small mask builds"));
        assert_eq!(mask.overlay_set_bits(), 2);
    }
}
