//! RGB A-to-B LUTs and their PCS encoding, ICC.1:2022 sections 10.10 to 10.12.

use alloc::vec::Vec;

use glam::Vec2;
use ocelli_core::exact_f32_integer;

use super::{
    IccError, Rgb, ToneCurve, encoding_range, lab_to_xyz, s15_fixed16, trc_curve, u16_at, u32_at,
    xyz_to_linear_srgb,
};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Lookup {
    input: Option<[ToneCurve; 3]>,
    grid: Option<Grid>,
    middle: Option<[ToneCurve; 3]>,
    matrix: Option<Matrix>,
    output: [ToneCurve; 3],
    encoding: PcsEncoding,
    pcs: [[f32; 3]; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PcsEncoding {
    Xyz16,
    Lab,
    LegacyLab16,
}

#[derive(Clone, Debug, PartialEq)]
struct Grid {
    size: [u8; 3],
    samples: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq)]
struct Matrix {
    rows: [[f32; 3]; 3],
    offset: [f32; 3],
}

pub(super) fn from_profile(
    bytes: &[u8],
    tags: &[([u8; 4], usize, usize)],
    intent: u32,
    lab: bool,
    pcs: [[f32; 3]; 3],
) -> Result<Lookup, IccError> {
    let (a, d) = match intent {
        0 => (b"A2B0", b"D2B0"),
        1 => (b"A2B1", b"D2B1"),
        2 => (b"A2B2", b"D2B2"),
        _ => return Err(IccError::LookupTableProfile),
    };
    // ICC.1 Table 25: the float tag for the selected intent takes priority.
    // This stage does not implement the multi-process type.
    if tags.iter().any(|(tag, _, _)| tag == d) {
        return Err(IccError::LookupTableProfile);
    }
    // The validated directory has unique signatures. Use the required
    // A2B0 transform when the preferred optional A-to-B tag is absent.
    let find = |name| tags.iter().find(|(tag, _, _)| *tag == name);
    let &(_, offset, len) = find(*a)
        .or_else(|| find(*b"A2B0"))
        .ok_or(IccError::LookupTableProfile)?;
    let payload = bytes.get(offset..offset + len).ok_or(IccError::Malformed)?;
    if payload.get(8..10) != Some(&[3, 3]) {
        return Err(IccError::LookupTableProfile);
    }
    match payload.get(..4) {
        Some(b"mft1") if lab => legacy(payload, 1, PcsEncoding::Lab, pcs),
        Some(b"mft2") => legacy(
            payload,
            2,
            if lab {
                PcsEncoding::LegacyLab16
            } else {
                PcsEncoding::Xyz16
            },
            pcs,
        ),
        Some(b"mAB ") if bytes.get(8) == Some(&4) => modern(
            payload,
            if lab {
                PcsEncoding::Lab
            } else {
                PcsEncoding::Xyz16
            },
            pcs,
        ),
        _ => Err(IccError::LookupTableProfile),
    }
}

fn legacy(
    bytes: &[u8],
    precision: usize,
    encoding: PcsEncoding,
    pcs: [[f32; 3]; 3],
) -> Result<Lookup, IccError> {
    // An RGB input legacy tag must carry an identity matrix.
    for (index, at) in (12..48).step_by(4).enumerate() {
        let expected = if index % 4 == 0 { 65_536 } else { 0 };
        if u32_at(bytes, at)? != expected {
            return Err(IccError::LookupTableProfile);
        }
    }
    let grid = [*bytes.get(10).ok_or(IccError::Malformed)?; 3];
    let (header, input_count, output_count) = if precision == 1 {
        (48, 256, 256)
    } else {
        (
            52,
            usize::from(u16_at(bytes, 48)?),
            usize::from(u16_at(bytes, 50)?),
        )
    };
    let (input, tables) = take_curve_tables(
        bytes.get(header..).ok_or(IccError::Malformed)?,
        precision,
        input_count,
    )?;
    let (grid, output) = Grid::take(grid, precision, tables)?;
    let (output, _) = take_curve_tables(output, precision, output_count)?;
    Ok(Lookup {
        input: Some(input),
        grid: Some(grid),
        middle: None,
        matrix: None,
        output,
        encoding,
        pcs,
    })
}

fn take_curve_tables(
    bytes: &[u8],
    precision: usize,
    count: usize,
) -> Result<([ToneCurve; 3], &[u8]), IccError> {
    if !(2..=4096).contains(&count) {
        return Err(IccError::Malformed);
    }
    let width = precision * count;
    let (tables, tail) = bytes
        .split_at_checked(width * 3)
        .ok_or(IccError::Malformed)?;
    let mut chunks = tables.chunks_exact(width);
    let mut curve = || {
        let bytes = chunks.next().ok_or(IccError::Malformed)?;
        let entries = sample_codes(bytes, precision)
            .into_iter()
            .map(|value| f32::from(value) / 65_535.0)
            .collect();
        let steps = f32::from(u16::try_from(count - 1).map_err(|_| IccError::Malformed)?);
        Ok(ToneCurve::Table { entries, steps })
    };
    Ok(([curve()?, curve()?, curve()?], tail))
}

fn sample_codes(bytes: &[u8], precision: usize) -> Vec<u16> {
    if precision == 1 {
        bytes.iter().map(|byte| u16::from(*byte) * 257).collect()
    } else {
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_be_bytes)
            .collect()
    }
}

fn modern(bytes: &[u8], encoding: PcsEncoding, pcs: [[f32; 3]; 3]) -> Result<Lookup, IccError> {
    let offsets = [12, 16, 20, 24, 28].map(|at| {
        let value = usize::try_from(u32_at(bytes, at)?).map_err(|_| IccError::Malformed)?;
        if value != 0 && (value < 32 || !value.is_multiple_of(4) || value >= bytes.len()) {
            return Err(IccError::Malformed);
        }
        Ok(value)
    });
    let [b, matrix, m, grid, a] = offsets;
    let offsets = [b?, matrix?, m?, grid?, a?];
    let [b, matrix, m, grid, a] = offsets;
    if b == 0 || (m == 0) != (matrix == 0) || (a == 0) != (grid == 0) {
        return Err(IccError::Malformed);
    }
    // ICC.1 section 10.12 permits sharing only among the curve sets.
    if (matrix != 0 && [b, m, grid, a].contains(&matrix))
        || (grid != 0 && [b, m, a].contains(&grid))
    {
        return Err(IccError::Malformed);
    }
    // Bound each element by the next physical offset.
    let element = |start: usize| {
        let end = offsets
            .iter()
            .copied()
            .filter(|offset| *offset > start)
            .min()
            .unwrap_or(bytes.len());
        (start != 0)
            .then(|| bytes.get(start..end).ok_or(IccError::Malformed))
            .transpose()
    };
    let grid = element(grid)?
        .map(|data| {
            let dims = data
                .get(..3)
                .ok_or(IccError::Malformed)?
                .try_into()
                .map_err(|_| IccError::Malformed)?;
            let precision = usize::from(*data.get(16).ok_or(IccError::Malformed)?);
            Grid::take(dims, precision, data.get(20..).ok_or(IccError::Malformed)?)
                .map(|(grid, _)| grid)
        })
        .transpose()?;
    Ok(Lookup {
        input: element(a)?.map(embedded_curves).transpose()?,
        grid,
        middle: element(m)?.map(embedded_curves).transpose()?,
        matrix: element(matrix)?.map(Matrix::parse).transpose()?,
        output: embedded_curves(element(b)?.ok_or(IccError::Malformed)?)?,
        encoding,
        pcs,
    })
}

fn embedded_curves(mut bytes: &[u8]) -> Result<[ToneCurve; 3], IccError> {
    let mut curve = |last: bool| {
        let size = match bytes.get(..4) {
            Some(b"curv") => {
                let count = usize::try_from(u32_at(bytes, 8)?).map_err(|_| IccError::Malformed)?;
                count
                    .checked_mul(2)
                    .and_then(|length| length.checked_add(12))
                    .ok_or(IccError::Malformed)?
            }
            Some(b"para") => {
                12 + match u16_at(bytes, 8)? {
                    0 => 4,
                    1 => 12,
                    2 => 16,
                    3 => 20,
                    4 => 28,
                    _ => return Err(IccError::UnsupportedCurve),
                }
            }
            _ => return Err(IccError::UnsupportedCurve),
        };
        let value = trc_curve(bytes.get(..size).ok_or(IccError::Malformed)?, (0, size))?;
        if !last {
            let aligned = size.next_multiple_of(4);
            if !bytes
                .get(size..aligned)
                .is_some_and(|pad| pad.iter().all(|byte| *byte == 0))
            {
                return Err(IccError::Malformed);
            }
            bytes = bytes.get(aligned..).ok_or(IccError::Malformed)?;
        }
        Ok(value)
    };
    Ok([curve(false)?, curve(false)?, curve(true)?])
}

impl Matrix {
    fn parse(bytes: &[u8]) -> Result<Self, IccError> {
        let row = |at| {
            Ok([
                s15_fixed16(bytes, at)?,
                s15_fixed16(bytes, at + 4)?,
                s15_fixed16(bytes, at + 8)?,
            ])
        };
        Ok(Self {
            rows: [row(0)?, row(12)?, row(24)?],
            offset: row(36)?,
        })
    }

    fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let [r, g, b] = self.rows;
        let [x, y, z] = self.offset;
        let mixed = |row: [f32; 3], offset: f32| {
            (row.into_iter().zip(rgb).map(|(a, b)| a * b).sum::<f32>() + offset).clamp(0.0, 1.0)
        };
        [mixed(r, x), mixed(g, y), mixed(b, z)]
    }
}

impl Grid {
    fn take(size: [u8; 3], precision: usize, bytes: &[u8]) -> Result<(Self, &[u8]), IccError> {
        if !matches!(precision, 1 | 2) || size.into_iter().any(|axis| axis < 2) {
            return Err(IccError::Malformed);
        }
        let count = size.into_iter().map(usize::from).product::<usize>() * 3 * precision;
        let (data, tail) = bytes.split_at_checked(count).ok_or(IccError::Malformed)?;
        Ok((
            Self {
                size,
                samples: sample_codes(data, precision),
            },
            tail,
        ))
    }

    fn interpolate(&self, input: [f32; 3]) -> [f32; 3] {
        let [_, g, b] = self.size.map(usize::from);
        let strides = [g * b * 3, b * 3, 3];
        let mut base = 0;
        let mut axes = [(0.0, 0); 3];
        for (((component, size), stride), entry) in
            input.into_iter().zip(self.size).zip(strides).zip(&mut axes)
        {
            let last = size - 1;
            let scaled = component.clamp(0.0, 1.0) * f32::from(last);
            let floor = Vec2::splat(scaled).floor().x;
            let index = exact_f32_integer(floor).map_or(0, |value| value.magnitude);
            let index = usize::try_from(index).unwrap_or(0).min(usize::from(last));
            base += index * stride;
            let next = if index < usize::from(last) { stride } else { 0 };
            *entry = (scaled - floor, next);
        }
        // Visit the tetrahedron's four grid points in decreasing fractional
        // axis order. Equal fractions give an interior edge zero weight.
        axes.sort_unstable_by(|(a, _), (b, _)| b.total_cmp(a));
        let [(f0, s0), (f1, s1), (f2, s2)] = axes;
        let weights = [
            (1.0 - f0, base),
            (f0 - f1, base + s0),
            (f1 - f2, base + s0 + s1),
            (f2, base + s0 + s1 + s2),
        ];
        let mut out = [0.0; 3];
        for (weight, index) in weights {
            if let Some(samples) = self.samples.get(index..index + 3) {
                for (out, sample) in out.iter_mut().zip(samples) {
                    *out += weight * f32::from(*sample);
                }
            }
        }
        out.map(|value| value / 65_535.0)
    }
}

impl Lookup {
    pub(super) fn heap_bytes(&self) -> usize {
        self.input
            .iter()
            .chain(self.middle.iter())
            .chain(core::iter::once(&self.output))
            .flatten()
            .map(ToneCurve::heap_bytes)
            .sum::<usize>()
            + self
                .grid
                .as_ref()
                .map_or(0, |grid| grid.samples.capacity() * size_of::<u16>())
    }

    pub(super) fn linear_rgb(&self, device: Rgb, depths: [u16; 3]) -> [f32; 3] {
        let max = depths.map(|depth| encoding_range(depth).unwrap_or(1.0));
        let [r, g, b] = max;
        let mut out = [device.r / r, device.g / g, device.b / b];
        if let Some(input) = &self.input {
            out = curves(input, out);
        }
        if let Some(grid) = &self.grid {
            out = grid.interpolate(out);
        }
        if let Some(middle) = &self.middle {
            out = curves(middle, out);
        }
        if let Some(matrix) = &self.matrix {
            out = matrix.apply(out);
        }
        let [l, a, b] = curves(&self.output, out);
        let xyz = match self.encoding {
            PcsEncoding::Xyz16 => [l, a, b].map(|value| value * (65_535.0 / 32_768.0)),
            PcsEncoding::Lab => lab_to_xyz([l * 100.0, a * 255.0 - 128.0, b * 255.0 - 128.0]),
            PcsEncoding::LegacyLab16 => lab_to_xyz([
                (l * (65_535.0 * 100.0 / 65_280.0)).min(100.0),
                a * (65_535.0 / 256.0) - 128.0,
                b * (65_535.0 / 256.0) - 128.0,
            ]),
        };
        xyz_to_linear_srgb(&self.pcs, xyz)
    }
}

fn curves([red, green, blue]: &[ToneCurve; 3], [r, g, b]: [f32; 3]) -> [f32; 3] {
    [
        red.evaluate(r.clamp(0.0, 1.0)),
        green.evaluate(g.clamp(0.0, 1.0)),
        blue.evaluate(b.clamp(0.0, 1.0)),
    ]
}
