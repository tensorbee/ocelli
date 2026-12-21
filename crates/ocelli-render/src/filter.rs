//! Source-grid display filters. PS3.3 C.11 supplies the display level.
//! The neighbourhood and blend are viewer policy, independent of the LUT.

/// One operation on a monochrome display plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    /// Median of nine values.
    Denoise,
    /// Separable binomial weights.
    Smooth,
    /// Add the difference from the smoothed value.
    Sharpen,
    /// Sobel L1 magnitude divided by four.
    Gradient,
}

impl FilterKind {
    /// Numeric operation for the GPU and render worker.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Denoise => 1,
            Self::Smooth => 2,
            Self::Sharpen => 3,
            Self::Gradient => 4,
        }
    }
}

/// One validated filter selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filter {
    kind: FilterKind,
    strength: u8,
}

/// Invalid request. No source samples are included.
#[derive(Debug, thiserror::Error)]
pub enum FilterError {
    /// Unsupported percentage.
    #[error("filter strength must be 25, 50, 75 or 100 percent")]
    Strength,
    /// Empty, overflowing or inconsistent layout.
    #[error("invalid display filter plane")]
    Layout,
}

impl Filter {
    /// # Errors
    /// Rejects strengths outside the four quarter steps.
    pub fn new(kind: FilterKind, strength: u8) -> Result<Self, FilterError> {
        match strength {
            25 | 50 | 75 | 100 => Ok(Self { kind, strength }),
            _ => Err(FilterError::Strength),
        }
    }

    /// Selected operation.
    #[must_use]
    pub const fn kind(self) -> FilterKind {
        self.kind
    }

    /// Contribution of the filtered byte, percent.
    #[must_use]
    pub const fn strength(self) -> u8 {
        self.strength
    }

    /// Evaluate one source texel. Bit 8 marks padding or a mask hit.
    /// Missing neighbours and excluded samples take the centre value.
    /// An unreadable in-bounds sample refuses the evaluation.
    pub fn at(
        self,
        index: usize,
        columns: usize,
        count: usize,
        mut read: impl FnMut(usize) -> Option<u32>,
    ) -> Option<u8> {
        if columns == 0
            || count > usize::MAX - 2
            || index >= count
            || !count.is_multiple_of(columns)
        {
            return None;
        }
        let centre = read(index)?;
        if centre > 511 {
            return None;
        }
        if centre > 255 {
            return u8::try_from(centre & 255).ok();
        }
        let mut values = [centre; 9];
        let x = index % columns;
        let y = index / columns;
        for (slot, value) in values.iter_mut().enumerate() {
            if slot == 4 {
                continue;
            }
            let Some(col) = (x + slot % 3).checked_sub(1).filter(|&v| v < columns) else {
                continue;
            };
            let Some(row) = (y + slot / 3)
                .checked_sub(1)
                .filter(|&v| v < count / columns)
            else {
                continue;
            };
            match read(row * columns + col)? {
                grey @ 0..=255 => *value = grey,
                256..=511 => (),
                _ => return None,
            }
        }
        let [a, b, c, d, e, f, g, h, i] = values;
        let result = match self.kind {
            FilterKind::Denoise => {
                values.sort_unstable();
                values[4]
            }
            FilterKind::Smooth | FilterKind::Sharpen => {
                let smooth = (a + c + g + i + 2 * (b + d + f + h) + 4 * e + 8) / 16;
                if self.kind == FilterKind::Smooth {
                    smooth
                } else {
                    (2 * e).saturating_sub(smooth).min(255)
                }
            }
            FilterKind::Gradient => {
                let dx = (a + 2 * d + g).abs_diff(c + 2 * f + i);
                let dy = (a + 2 * b + c).abs_diff(g + 2 * h + i);
                ((dx + dy + 2) / 4).min(255)
            }
        };
        let weight = u32::from(self.strength);
        u8::try_from((result * weight + centre * (100 - weight) + 50) / 100).ok()
    }
}
