//! Brick addressing and residency.
//!
//! HLD section 19's layout, read at brick scale, and section 30's edge.
//! The edge numbers live in [`BrickGrid::new`] and nowhere else. Chunked
//! addressing is the only path: a volume of one brick and a volume of
//! several hundred use this constructor.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::{Admission, Budgeted, CacheTier, Lru, Pressure};

/// A volume identity inside a [`BrickKey`].
///
/// A `u64` rather than a UID string, on the same reasoning as [`crate::SeriesId`].
/// Assigning an id belongs to whoever owns the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VolumeId(pub u64);

/// The sample a brick stores, including the sign sixteen-bit data needs.
///
/// [`BrickWidth`] collapses the two sixteen-bit kinds because they share an
/// edge. The upload format cannot. `I16` and `U16` are different numbers
/// with the same bytes, which is PS3.3 C.7.6.3 Pixel Representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BrickSample {
    /// Unsigned eight-bit. Edge 128.
    U8,
    /// Signed sixteen-bit. Edge 64.
    I16,
    /// Unsigned sixteen-bit. Edge 64.
    U16,
    /// Thirty-two-bit float. Edge 64.
    F32,
}

impl BrickSample {
    /// Bytes one voxel occupies.
    pub const fn bytes_per_voxel(self) -> usize {
        match self {
            Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::F32 => 4,
        }
    }

    /// The edge class. Signed and unsigned sixteen-bit samples share it.
    pub const fn width(self) -> BrickWidth {
        match self {
            Self::U8 => BrickWidth::EightBit,
            Self::I16 | Self::U16 => BrickWidth::SixteenBit,
            Self::F32 => BrickWidth::Float32,
        }
    }
}

/// The sample width that chooses a brick edge.
///
/// Signed and unsigned sixteen-bit samples are one width. The volume crate
/// converts its own voxel kind into this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BrickWidth {
    /// One byte per voxel. Edge 128.
    EightBit,
    /// Two bytes per voxel. Edge 64.
    SixteenBit,
    /// Four bytes per voxel. Edge 64.
    Float32,
}

impl BrickWidth {
    /// Bytes one voxel occupies. This is not the edge.
    pub const fn bytes_per_voxel(self) -> usize {
        match self {
            Self::EightBit => 1,
            Self::SixteenBit => 2,
            Self::Float32 => 4,
        }
    }
}

/// One brick of one volume, timepoint and level of detail.
///
/// The ordering is the `BTreeMap` ordering [`Lru`] is built on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BrickKey {
    /// The volume this brick was cut from.
    pub volume: VolumeId,
    /// Zero-based timepoint. Ordinary volumes use zero.
    pub time: u32,
    /// The multiscale level. Phase 1 stores level 0.
    pub level: u32,
    /// The brick coordinate, x then y then z.
    pub brick: [u32; 3],
}

/// A voxel or a brick coordinate that is outside the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrickError {
    /// `value` on `axis` is not a voxel of the volume. Axes are 0, 1, 2.
    VoxelOutOfRange { axis: u8, value: u32 },
    /// `value` on `axis` is not a brick of the grid. Axes are 0, 1, 2.
    BrickOutOfRange { axis: u8, value: u32 },
}

/// The brick decomposition of one level of one volume.
///
/// Pure arithmetic over `dims`. No allocation and no I/O.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrickGrid {
    /// Zero-based timepoint shared by the bricks enumerated from this grid.
    pub time: u32,
    /// Voxel dimensions, x then y then z.
    pub dims: [u32; 3],
    /// The brick edge in voxels. Set only by [`BrickGrid::new`].
    pub edge: u32,
    /// How many bricks cover `dims`, ceiling division per axis.
    pub grid: [u32; 3],
    /// The level these bricks belong to. [`BrickGrid::new`] starts at 0.
    pub level: u32,
}

impl BrickGrid {
    /// Decompose `dims` for `voxel`. One match owns the edge.
    pub fn new(dims: [u32; 3], voxel: BrickWidth) -> Self {
        let edge = match voxel {
            BrickWidth::EightBit => 128,
            BrickWidth::SixteenBit => 64,
            BrickWidth::Float32 => 64,
        };
        let [dx, dy, dz] = dims;
        Self {
            time: 0,
            dims,
            edge,
            grid: [ceil_div(dx, edge), ceil_div(dy, edge), ceil_div(dz, edge)],
            level: 0,
        }
    }

    /// The brick containing a voxel, one component per axis.
    ///
    /// # Errors
    ///
    /// [`BrickError::VoxelOutOfRange`] when a component is past `dims`.
    pub fn brick_of(&self, voxel: [u32; 3]) -> Result<[u32; 3], BrickError> {
        self.voxel_in_range(voxel)?;
        let [x, y, z] = voxel;
        Ok([
            div_edge(x, self.edge),
            div_edge(y, self.edge),
            div_edge(z, self.edge),
        ])
    }

    /// The voxel offset of a brick origin within the level.
    ///
    /// # Errors
    ///
    /// [`BrickError::BrickOutOfRange`] when a component is past `grid`.
    pub fn origin_of(&self, brick: [u32; 3]) -> Result<[u32; 3], BrickError> {
        self.brick_in_range(brick)?;
        let [x, y, z] = brick;
        Ok([
            mul_edge(x, self.edge, 0)?,
            mul_edge(y, self.edge, 1)?,
            mul_edge(z, self.edge, 2)?,
        ])
    }

    /// The true extent of a brick, clipped at the volume faces.
    ///
    /// # Errors
    ///
    /// [`BrickError::BrickOutOfRange`] when `brick` is outside the grid.
    pub fn extent_of(&self, brick: [u32; 3]) -> Result<[u32; 3], BrickError> {
        let [ox, oy, oz] = self.origin_of(brick)?;
        let [dx, dy, dz] = self.dims;
        Ok([
            clipped(dx, ox, self.edge),
            clipped(dy, oy, self.edge),
            clipped(dz, oz, self.edge),
        ])
    }

    /// The linear brick index, x fastest, then y, then z.
    ///
    /// # Errors
    ///
    /// [`BrickError::BrickOutOfRange`] when `brick` is outside the grid, or
    /// when the index does not fit in `u64` and then in `usize`. The error
    /// carries axis 2 and the z component.
    pub fn index_of(&self, brick: [u32; 3]) -> Result<usize, BrickError> {
        self.brick_in_range(brick)?;
        let [x, y, z] = brick;
        let [gx, gy, _] = self.grid;
        let wide = checked_linear(x, y, z, gx, gy)
            .ok_or(BrickError::BrickOutOfRange { axis: 2, value: z })?;
        usize::try_from(wide).map_err(|_err| BrickError::BrickOutOfRange { axis: 2, value: z })
    }

    /// The volume byte offset of a voxel.
    ///
    /// Section 19 layout: `((z * dims[1] + y) * dims[0] + x) * bytes_per_voxel`.
    /// Each product is a checked `u64`, then narrowed once.
    ///
    /// # Errors
    ///
    /// [`BrickError::VoxelOutOfRange`] when `voxel` is outside `dims`, or when
    /// the address does not fit in `u64` and then in `usize`. The error
    /// carries axis 2 and the z component.
    pub fn byte_offset(
        &self,
        voxel: [u32; 3],
        bytes_per_voxel: usize,
    ) -> Result<usize, BrickError> {
        self.voxel_in_range(voxel)?;
        let [x, y, z] = voxel;
        let [dx, dy, _] = self.dims;
        let out = BrickError::VoxelOutOfRange { axis: 2, value: z };
        let linear = checked_linear(x, y, z, dx, dy).ok_or(out)?;
        let width = u64::try_from(bytes_per_voxel).map_err(|_err| out)?;
        let bytes = linear.checked_mul(width).ok_or(out)?;
        usize::try_from(bytes).map_err(|_err| out)
    }

    fn voxel_in_range(&self, voxel: [u32; 3]) -> Result<(), BrickError> {
        let [x, y, z] = voxel;
        let [dx, dy, dz] = self.dims;
        if x >= dx {
            return Err(BrickError::VoxelOutOfRange { axis: 0, value: x });
        }
        if y >= dy {
            return Err(BrickError::VoxelOutOfRange { axis: 1, value: y });
        }
        if z >= dz {
            return Err(BrickError::VoxelOutOfRange { axis: 2, value: z });
        }
        Ok(())
    }

    fn brick_in_range(&self, brick: [u32; 3]) -> Result<(), BrickError> {
        let [x, y, z] = brick;
        let [gx, gy, gz] = self.grid;
        if x >= gx {
            return Err(BrickError::BrickOutOfRange { axis: 0, value: x });
        }
        if y >= gy {
            return Err(BrickError::BrickOutOfRange { axis: 1, value: y });
        }
        if z >= gz {
            return Err(BrickError::BrickOutOfRange { axis: 2, value: z });
        }
        Ok(())
    }
}

/// Ceiling division. `edge` is 64 or 128, so the widen is what keeps a `dim`
/// near `u32::MAX` from wrapping the sum.
fn ceil_div(dim: u32, edge: u32) -> u32 {
    let wide = u64::from(dim).div_ceil(u64::from(edge));
    u32::try_from(wide).unwrap_or(u32::MAX)
}

fn div_edge(value: u32, edge: u32) -> u32 {
    match edge {
        0 => 0,
        _ => value / edge,
    }
}

/// `((z * dy + y) * dx + x)` in `u64`. `None` when a product does not fit.
fn checked_linear(x: u32, y: u32, z: u32, dx: u32, dy: u32) -> Option<u64> {
    let zy = u64::from(z).checked_mul(u64::from(dy))?;
    let row = zy.checked_add(u64::from(y))?;
    let slab = row.checked_mul(u64::from(dx))?;
    slab.checked_add(u64::from(x))
}

fn mul_edge(value: u32, edge: u32, axis: u8) -> Result<u32, BrickError> {
    match value.checked_mul(edge) {
        Some(product) => Ok(product),
        None => Err(BrickError::BrickOutOfRange { axis, value }),
    }
}

fn clipped(dim: u32, origin: u32, edge: u32) -> u32 {
    let rest = dim.saturating_sub(origin);
    if rest < edge { rest } else { edge }
}

/// The voxels of one brick, x fastest, at true extent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Brick {
    /// Voxels along x, y and z. An edge brick is shorter than the edge.
    pub extent: [u32; 3],
    /// The allocated samples, contiguous in x and packed across rows.
    pub samples: Vec<u8>,
    /// Which integer or float those bytes are. The width alone cannot say.
    pub sample: BrickSample,
}

impl Brick {
    /// Copy one brick out of a volume buffer.
    ///
    /// A brick is contiguous in x and strided in y and z. The copy is the
    /// only place the volume layout and the brick layout meet, and it is an
    /// assembly call, not a render-loop call. `sample` is the kind those bytes
    /// are, and it is stored on the brick. Signed and unsigned sixteen-bit
    /// samples share a byte width and do not share an upload format.
    ///
    /// # Errors
    ///
    /// [`BrickError::BrickOutOfRange`] when `brick` is outside `grid`.
    /// [`BrickError::VoxelOutOfRange`] when a source row is not in `volume`.
    pub fn cut(
        grid: &BrickGrid,
        brick: [u32; 3],
        volume: &[u8],
        sample: BrickSample,
    ) -> Result<Self, BrickError> {
        Self::cut_into(grid, brick, volume, sample, Vec::new())
    }

    /// Copy one brick into a caller-provided sample buffer.
    ///
    /// The buffer keeps its capacity, so a reused staging buffer cuts a
    /// miss without allocating. The returned brick owns that buffer, which
    /// is what the graph keeps as its replay stamp.
    ///
    /// # Errors
    ///
    /// [`BrickError::BrickOutOfRange`] when `brick` is outside `grid`.
    /// [`BrickError::VoxelOutOfRange`] when a source row is not in `volume`.
    pub fn cut_into(
        grid: &BrickGrid,
        brick: [u32; 3],
        volume: &[u8],
        sample: BrickSample,
        mut samples: Vec<u8>,
    ) -> Result<Self, BrickError> {
        let extent = grid.extent_of(brick)?;
        let [ex, ey, ez] = extent;
        let [ox, oy, oz] = grid.origin_of(brick)?;
        let bytes_per_voxel = sample.bytes_per_voxel();
        let row = match usize::try_from(ex)
            .ok()
            .and_then(|count| count.checked_mul(bytes_per_voxel))
        {
            Some(row) => row,
            None => {
                return Err(BrickError::VoxelOutOfRange { axis: 0, value: ex });
            }
        };
        let rows = u64::from(ey).saturating_mul(u64::from(ez));
        let total = match usize::try_from(rows)
            .ok()
            .and_then(|count| count.checked_mul(row))
        {
            Some(total) => total,
            None => {
                return Err(BrickError::VoxelOutOfRange { axis: 2, value: ez });
            }
        };
        samples.clear();
        samples.resize(total, 0);
        let mut written = 0usize;
        let mut dz = 0u32;
        while dz < ez {
            let z = match oz.checked_add(dz) {
                Some(z) => z,
                None => {
                    return Err(BrickError::VoxelOutOfRange { axis: 2, value: oz });
                }
            };
            let mut dy = 0u32;
            while dy < ey {
                let y = match oy.checked_add(dy) {
                    Some(y) => y,
                    None => {
                        return Err(BrickError::VoxelOutOfRange { axis: 1, value: oy });
                    }
                };
                let offset = grid.byte_offset([ox, y, z], bytes_per_voxel)?;
                let end = match offset.checked_add(row) {
                    Some(end) => end,
                    None => {
                        return Err(BrickError::VoxelOutOfRange { axis: 0, value: ox });
                    }
                };
                let Some(src) = volume.get(offset..end) else {
                    return Err(BrickError::VoxelOutOfRange { axis: 0, value: ox });
                };
                let dest_end = match written.checked_add(row) {
                    Some(dest_end) => dest_end,
                    None => {
                        return Err(BrickError::VoxelOutOfRange { axis: 0, value: ex });
                    }
                };
                let Some(dst) = samples.get_mut(written..dest_end) else {
                    return Err(BrickError::VoxelOutOfRange { axis: 0, value: ex });
                };
                dst.copy_from_slice(src);
                written = dest_end;
                dy += 1;
            }
            dz += 1;
        }
        Ok(Self {
            extent,
            samples,
            sample,
        })
    }
}

impl Budgeted for Brick {
    /// The allocated buffer, which is what this entry costs its tier.
    fn bytes(&self) -> usize {
        self.samples.len()
    }
}

/// What one [`BrickCache::release_volume`] released.
///
/// A volume release has no ring kind, because no volume or brick event
/// exists today. The summary is the caller's observation instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReleaseSummary {
    /// The bricks that left, over every level of the volume.
    pub entries: usize,
    /// Their host buffer lengths, summed. `pressure().used` drops by
    /// exactly this.
    pub bytes: usize,
}

/// Resident bricks for one GPU budget.
///
/// The bytes are still a host buffer. F-043's upload takes the brick by
/// value and drops it after the copy, so one brick is not counted here and
/// in a texture. A refused upload returns the brick and the caller may
/// insert it, which is the tier C path.
pub struct BrickCache {
    bricks: Lru<BrickKey, Brick>,
}

impl BrickCache {
    /// An empty GPU-tier cache holding at most `budget` bytes.
    pub fn new(budget: usize) -> Self {
        Self {
            bricks: Lru::new(CacheTier::Gpu, budget),
        }
    }

    /// Insert one brick. The [`Admission`] is returned unchanged.
    pub fn insert(&mut self, key: BrickKey, brick: Brick) -> Admission<BrickKey, Brick> {
        self.bricks.insert(key, brick)
    }

    /// The brick, if it is resident. A hit is a use.
    pub fn get(&mut self, key: &BrickKey) -> Option<&Brick> {
        self.bricks.get(key)
    }

    /// Remove one brick without calling it an eviction.
    pub fn remove(&mut self, key: &BrickKey) -> Option<Brick> {
        self.bricks.remove(key)
    }

    /// Release every brick of every level of `volume`.
    ///
    /// Explicit release, not an eviction, over one range removal. A repeat
    /// call finds nothing held and returns zeros.
    pub fn release_volume(&mut self, volume: VolumeId) -> ReleaseSummary {
        self.release_time_range(volume, 0, u32::MAX)
    }

    /// Release all levels of one timepoint and keep its temporal peers.
    pub fn release_timepoint(&mut self, volume: VolumeId, time: u32) -> ReleaseSummary {
        self.release_time_range(volume, time, time)
    }

    fn release_time_range(
        &mut self,
        volume: VolumeId,
        first_time: u32,
        last_time: u32,
    ) -> ReleaseSummary {
        let released = self.bricks.remove_range(
            BrickKey {
                volume,
                time: first_time,
                level: 0,
                brick: [0, 0, 0],
            }..=BrickKey {
                volume,
                time: last_time,
                level: u32::MAX,
                brick: [u32::MAX; 3],
            },
        );
        ReleaseSummary {
            entries: released.len(),
            bytes: released.iter().map(|(_, brick)| brick.bytes()).sum(),
        }
    }

    /// The GPU tier's pressure. A reading is not a use.
    pub fn pressure(&self) -> Pressure {
        self.bricks.pressure()
    }

    /// The bricks of `grid.level` that `get` would miss, in [`BrickGrid::index_of`] order.
    ///
    /// This does not touch recency.
    pub fn missing(&self, volume: VolumeId, grid: &BrickGrid) -> Vec<BrickKey> {
        let mut missing = Vec::new();
        let [gx, gy, gz] = grid.grid;
        let mut z = 0u32;
        while z < gz {
            let mut y = 0u32;
            while y < gy {
                let mut x = 0u32;
                while x < gx {
                    let key = BrickKey {
                        volume,
                        time: grid.time,
                        level: grid.level,
                        brick: [x, y, z],
                    };
                    if !self.bricks.contains_key(&key) {
                        missing.push(key);
                    }
                    x += 1;
                }
                y += 1;
            }
            z += 1;
        }
        missing
    }

    /// Whether every brick of `grid.level` for `volume` is resident.
    ///
    /// An empty grid is not a complete level.
    pub fn is_resident(&self, volume: VolumeId, grid: &BrickGrid) -> bool {
        let [gx, gy, gz] = grid.grid;
        if gx == 0 || gy == 0 || gz == 0 {
            return false;
        }
        self.missing(volume, grid).is_empty()
    }
}

// F-122. GPU residency admission. The atlas cell is the allocated backing,
// not the brick's tight payload, so an edge brick pays for a whole padded
// cell. This is the one map for GPU residency beside `BrickCache`, which
// keeps host bricks.

/// The four atlas sample formats. Signed and unsigned sixteen-bit cells
/// share an edge and differ only in the atlas texture element type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AtlasFormat {
    /// One byte per voxel. Edge 128.
    U8,
    /// Signed two bytes per voxel. Edge 64.
    I16,
    /// Unsigned two bytes per voxel. Edge 64.
    U16,
    /// Four bytes per voxel. Edge 64.
    F32,
}

/// Estimated atlas cells and indirection for one selected view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChunkFootprint {
    /// Padded cells touched by the view.
    pub cells: u32,
    /// Bytes for all selected padded cells.
    pub cell_bytes: u64,
    /// Entries in the complete selected-level grid.
    pub grid_bricks: u32,
    /// Bytes for the full indirection table.
    pub indirection_bytes: u64,
    /// Cells and indirection together, without reserves or speculation.
    pub estimated_bytes: u64,
}

impl AtlasFormat {
    /// Every format a bank can hold, for allocation-free iteration.
    pub const ALL: [Self; 4] = [Self::U8, Self::I16, Self::U16, Self::F32];

    /// The brick edge a cell of this format stores.
    pub const fn cell_edge(self) -> u32 {
        match self {
            Self::U8 => 128,
            Self::I16 | Self::U16 | Self::F32 => 64,
        }
    }

    /// Bytes one voxel occupies in this format.
    pub const fn bytes_per_voxel(self) -> u32 {
        match self {
            Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::F32 => 4,
        }
    }

    /// Bytes one padded cell occupies. This is `edge^3 * bytes_per_voxel`,
    /// never the brick's true extent.
    pub const fn cell_bytes(self) -> usize {
        let edge = self.cell_edge() as usize;
        edge * edge * edge * self.bytes_per_voxel() as usize
    }

    /// Price the selected footprint independently of GPU admission.
    pub fn chunk_footprint(self, cells: u32, grid_bricks: u32) -> Option<ChunkFootprint> {
        let cell_bytes = u64::try_from(self.cell_bytes())
            .ok()?
            .checked_mul(u64::from(cells))?;
        let indirection_bytes = u64::from(grid_bricks).checked_mul(4)?;
        Some(ChunkFootprint {
            cells,
            cell_bytes,
            grid_bricks,
            indirection_bytes,
            estimated_bytes: cell_bytes.checked_add(indirection_bytes)?,
        })
    }

    /// The format a brick sample stores in.
    pub const fn of_sample(sample: BrickSample) -> Self {
        match sample {
            BrickSample::U8 => Self::U8,
            BrickSample::I16 => Self::I16,
            BrickSample::U16 => Self::U16,
            BrickSample::F32 => Self::F32,
        }
    }
}

/// The budget and reserves one [`Residency`] starts with.
///
/// `staging_cells` is the reusable upload scratch, one cell. `retiring_cells`
/// is the queue-safe retirement reserve, sixteen cells. Both are charged
/// before any cell is admitted, so a trial never over-commits the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResidencyConfig {
    /// The byte budget for atlas cells, indirection and reserves.
    pub budget: usize,
    /// Cells reserved for the reusable upload scratch.
    pub staging_cells: u32,
    /// Cells reserved for storage that is retiring after queue safety.
    pub retiring_cells: u32,
}

impl ResidencyConfig {
    /// The product default: 256 MiB, one staging cell, sixteen retiring.
    pub const fn new(budget: usize) -> Self {
        Self {
            budget,
            staging_cells: 1,
            retiring_cells: 16,
        }
    }

    /// Replace the retiring reserve, for a focused budget fixture.
    pub const fn with_retiring_cells(mut self, cells: u32) -> Self {
        self.retiring_cells = cells;
        self
    }
}

/// One committed atlas cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CellRecord {
    index: u32,
    format: AtlasFormat,
    generation: u64,
    speculative: bool,
    used_at: u64,
}

/// One format bank's cell pool.
#[derive(Clone, Debug)]
struct Bank {
    max_dim: u32,
    cells: [u32; 3],
    capacity: u32,
    committed: u32,
    retiring: u32,
    next_index: u32,
    free: Vec<u32>,
    retiring_indices: Vec<u32>,
    allocated_bytes: usize,
}

/// The observable counters a focused receipt reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResidencyStats {
    /// Reused committed keys.
    pub hits: u64,
    /// Committed keys that needed a new cell.
    pub misses: u64,
    /// Cells admitted.
    pub admissions: u64,
    /// Cells evicted under pressure.
    pub evictions: u64,
    /// Cells explicitly released.
    pub releases: u64,
    /// Cells that left retirement at queue safety.
    pub retired: u64,
    /// Speculative cells admitted by lookahead.
    pub speculative_admissions: u64,
    /// Speculative cells released before mandatory demand needed them.
    pub speculative_releases: u64,
    /// Speculative cells promoted to mandatory by an accepted bind.
    pub speculative_promotions: u64,
    /// Trials refused for pressure.
    pub refusals: u64,
    /// The highest `used` ever observed.
    pub peak_used: usize,
}

/// One transactional admission. `begin` pins the union, `commit` keeps it and
/// `rollback` releases only the pins it added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trial {
    format: AtlasFormat,
    /// Keys that need a cell, with the cell index the graph writes into.
    pub upload: Vec<(BrickKey, u32)>,
    /// Keys already resident and reused.
    pub reused: Vec<BrickKey>,
    /// A bank growth the graph applies before writing the uploads.
    pub grown: Option<([u32; 3], u32)>,
    generation: u64,
    speculative: bool,
    pins: Vec<BrickKey>,
}

/// GPU atlas residency under one byte budget.
///
/// The atlas pool for a format is a fixed cell capacity charged in full.
/// Eviction and release move a cell to retiring, where its slot stays charged
/// and unreusable until [`Residency::settle`] records queue safety. Growth
/// charges the new capacity and leaves the old capacity retiring until the
/// same point.
pub struct Residency {
    config: ResidencyConfig,
    banks: BTreeMap<AtlasFormat, Bank>,
    cells: BTreeMap<BrickKey, CellRecord>,
    pins: BTreeMap<BrickKey, u32>,
    indirections: BTreeMap<u32, usize>,
    reserve_bytes: usize,
    max_cell_bytes: usize,
    retiring_bytes: usize,
    clock: u64,
    stats: ResidencyStats,
}

impl Residency {
    /// An empty residency over `config`.
    pub fn new(config: ResidencyConfig) -> Self {
        Self {
            config,
            banks: BTreeMap::new(),
            cells: BTreeMap::new(),
            pins: BTreeMap::new(),
            indirections: BTreeMap::new(),
            reserve_bytes: 0,
            max_cell_bytes: 0,
            retiring_bytes: 0,
            clock: 0,
            stats: ResidencyStats::default(),
        }
    }

    /// The byte budget.
    pub fn budget(&self) -> usize {
        self.config.budget
    }

    /// Bytes physically allocated for committed capacity, reserves,
    /// indirection and storage retiring after queue safety.
    pub fn used(&self) -> usize {
        self.banks
            .values()
            .map(|bank| bank.allocated_bytes)
            .sum::<usize>()
            .saturating_add(self.reserve_bytes)
            .saturating_add(self.indirections.values().copied().sum::<usize>())
            .saturating_add(self.retiring_bytes)
    }

    /// This tier's pressure signal. A reading is not a use.
    pub fn pressure(&self) -> Pressure {
        Pressure {
            tier: CacheTier::Gpu,
            used: self.used(),
            budget: self.config.budget,
        }
    }

    /// Configure a format bank at a device 3D limit. The reserve grows to
    /// seventeen cells of the largest active cell format.
    ///
    /// # Errors
    ///
    /// [`Pressure`] when the reserve alone does not fit the budget.
    pub fn configure_bank(&mut self, format: AtlasFormat, max_dim: u32) -> Result<(), Pressure> {
        let cell = format.cell_bytes();
        if !self.banks.contains_key(&format) {
            if cell > self.max_cell_bytes {
                let reserve_cells =
                    usize::try_from(self.config.staging_cells + self.config.retiring_cells)
                        .unwrap_or(usize::MAX);
                let extra = cell
                    .saturating_sub(self.max_cell_bytes)
                    .saturating_mul(reserve_cells);
                if self.used().saturating_add(extra) > self.config.budget {
                    return Err(self.pressure());
                }
                self.reserve_bytes = self.reserve_bytes.saturating_add(extra);
                self.max_cell_bytes = cell;
            }
            self.banks.insert(
                format,
                Bank {
                    max_dim,
                    cells: [0, 0, 0],
                    capacity: 0,
                    committed: 0,
                    retiring: 0,
                    next_index: 0,
                    free: Vec::new(),
                    retiring_indices: Vec::new(),
                    allocated_bytes: 0,
                },
            );
        }
        Ok(())
    }

    /// The largest packed cell count this bank can reach while every other
    /// bank and reserve keeps its current allocation.
    pub fn max_cells(&self, format: AtlasFormat) -> u32 {
        self.max_cells_less(format, 0)
    }

    /// [`Self::max_cells`] with `extra` bytes charged first, without changing
    /// any charge. The worker asks this for the indirection a row will own
    /// before it uploads a cell, so the upload never leaves no room for the
    /// table.
    pub fn max_cells_less(&self, format: AtlasFormat, extra: usize) -> u32 {
        let Some(bank) = self.banks.get(&format) else {
            return 0;
        };
        let other = self
            .used()
            .saturating_sub(bank.allocated_bytes)
            .saturating_sub(self.retiring_bytes)
            .saturating_add(extra);
        let available = self.config.budget.saturating_sub(other);
        let cell = format.cell_bytes();
        if cell == 0 {
            return 0;
        }
        let cells = u32::try_from(available / cell).unwrap_or(u32::MAX);
        pack_fit(cells, format.cell_edge(), bank.max_dim).map_or(0, |(_, total)| total)
    }

    /// The committed capacity of a bank in cells.
    pub fn capacity(&self, format: AtlasFormat) -> u32 {
        self.banks.get(&format).map_or(0, |bank| bank.capacity)
    }

    /// The packed cell grid of a bank.
    pub fn cells(&self, format: AtlasFormat) -> [u32; 3] {
        self.banks.get(&format).map_or([0, 0, 0], |bank| bank.cells)
    }

    /// Committed cells across every bank.
    pub fn resident(&self) -> usize {
        self.cells.len()
    }

    /// Cells retiring after queue safety.
    pub fn retiring(&self) -> u32 {
        self.banks.values().map(|bank| bank.retiring).sum()
    }

    /// Whether `key` holds a committed cell.
    pub fn is_resident(&self, key: &BrickKey) -> bool {
        self.cells.contains_key(key)
    }

    /// The atlas cell index of `key`.
    pub fn cell_index(&self, key: &BrickKey) -> Option<u32> {
        self.cells.get(key).map(|cell| cell.index)
    }

    /// The atlas format of `key`, when it holds a cell.
    pub fn cell_format(&self, key: &BrickKey) -> Option<AtlasFormat> {
        self.cells.get(key).map(|cell| cell.format)
    }

    /// Whether `key` is speculative prefetch rather than mandatory demand.
    pub fn is_speculative(&self, key: &BrickKey) -> bool {
        self.cells.get(key).is_some_and(|cell| cell.speculative)
    }

    /// Re-point an already committed cell at new bytes in the same format.
    ///
    /// Returns the cell index to write. A missing key, or one whose format
    /// differs, returns `None` and the caller admits a fresh cell. The cell
    /// index does not change, so a bound row's indirection entry stays valid
    /// and it reads the new bytes without another bind.
    pub fn replace(
        &mut self,
        key: &BrickKey,
        format: AtlasFormat,
        speculative: bool,
    ) -> Option<u32> {
        let used_at = self.tick();
        let cell = self.cells.get_mut(key)?;
        if cell.format != format {
            return None;
        }
        cell.used_at = used_at;
        cell.speculative = speculative;
        Some(cell.index)
    }

    /// Every resident key of `volume`.
    pub fn keys_of_volume(&self, volume: VolumeId) -> Vec<BrickKey> {
        self.cells
            .keys()
            .filter(|key| key.volume == volume)
            .copied()
            .collect()
    }

    /// Every resident key, in `BrickKey` order.
    pub fn resident_keys(&self) -> Vec<BrickKey> {
        self.cells.keys().copied().collect()
    }

    /// Free cells in a bank: capacity minus committed and retiring cells.
    pub fn free_slots(&self, format: AtlasFormat) -> u32 {
        self.banks.get(&format).map_or(0, |bank| {
            bank.capacity
                .saturating_sub(bank.committed)
                .saturating_sub(bank.retiring)
        })
    }

    /// Slots a settle makes reusable: capacity minus committed cells. A
    /// retiring cell is already out of `committed`, so it counts here.
    pub fn reusable_slots(&self, format: AtlasFormat) -> u32 {
        self.banks
            .get(&format)
            .map_or(0, |bank| bank.capacity.saturating_sub(bank.committed))
    }

    /// Resident cells of `volume`, counted without collecting.
    pub fn volume_resident(&self, volume: VolumeId) -> usize {
        self.cells.keys().filter(|key| key.volume == volume).count()
    }

    /// Whether `volume` holds a cell in `format`.
    pub fn volume_has_format(&self, volume: VolumeId, format: AtlasFormat) -> bool {
        self.cells
            .iter()
            .any(|(key, cell)| key.volume == volume && cell.format == format)
    }

    /// Fill `out` with the resident keys of `volume`, reusing its capacity.
    pub fn keys_of_volume_into(&self, volume: VolumeId, out: &mut Vec<BrickKey>) {
        out.clear();
        out.extend(
            self.cells
                .keys()
                .filter(|key| key.volume == volume)
                .copied(),
        );
    }

    /// The least-recently-used unpinned key of `format`, speculative first,
    /// `BrickKey` order breaking a use tie. One pass, no allocation.
    pub fn lru_unpinned_one(&self, format: AtlasFormat) -> Option<BrickKey> {
        self.cells
            .iter()
            .filter(|(key, cell)| cell.format == format && self.pinned(key) == 0)
            .min_by(|(left_key, left), (right_key, right)| {
                left.speculative
                    .cmp(&right.speculative)
                    .reverse()
                    .then(left.used_at.cmp(&right.used_at))
                    .then(left_key.cmp(right_key))
            })
            .map(|(key, _)| *key)
    }

    /// How many rows currently pin `key`.
    pub fn pinned(&self, key: &BrickKey) -> u32 {
        self.pins.get(key).copied().unwrap_or(0)
    }

    /// Pin `key` for one row. Returns false when it is not resident.
    ///
    /// A binding pins the keys it samples so no eviction can take their cells
    /// while the row can still encode. Uploads do not pin: they admit a cell
    /// and hand it to the next bind.
    pub fn pin(&mut self, key: &BrickKey) -> bool {
        if !self.cells.contains_key(key) {
            return false;
        }
        *self.pins.entry(*key).or_insert(0) += 1;
        true
    }

    /// The observable counters.
    pub fn stats(&self) -> ResidencyStats {
        self.stats
    }

    /// Record an accepted bind over `keys`. A resident key is one hit, a key
    /// admitted by this bind is one miss, and a speculative cell the bind
    /// samples becomes mandatory. The counts are applied once, after the
    /// bind is accepted, never per upload.
    pub fn note_bind(&mut self, keys: &[BrickKey], hits: u64, misses: u64) {
        for key in keys {
            if let Some(cell) = self.cells.get_mut(key)
                && cell.speculative
            {
                cell.speculative = false;
                self.stats.speculative_promotions =
                    self.stats.speculative_promotions.saturating_add(1);
            }
        }
        self.stats.hits = self.stats.hits.saturating_add(hits);
        self.stats.misses = self.stats.misses.saturating_add(misses);
    }

    /// Charge one row's indirection storage.
    ///
    /// # Errors
    ///
    /// [`Pressure`] when the charge does not fit the budget.
    pub fn charge_indirection(&mut self, row: u32, bytes: usize) -> Result<(), Pressure> {
        let previous = self.indirections.insert(row, bytes).unwrap_or(0);
        let used = self.used();
        if used > self.config.budget {
            self.indirections.insert(row, previous);
            return Err(self.pressure());
        }
        self.note_peak();
        Ok(())
    }

    /// Release one row's indirection storage.
    pub fn release_indirection(&mut self, row: u32) {
        self.indirections.remove(&row);
    }

    /// Begin a transactional admission of `keys` in `format`.
    ///
    /// The union is deduplicated and pinned. A key from an older generation
    /// is a miss and its cell is replaced. A bank grows only for mandatory
    /// demand, never for speculation. The caller applies `grown` to the
    /// texture, writes every `upload` cell, then commits.
    ///
    /// # Errors
    ///
    /// [`Pressure`] when the mandatory union cannot fit. Nothing is admitted
    /// and no committed cell is evicted.
    pub fn begin(
        &mut self,
        format: AtlasFormat,
        keys: &[BrickKey],
        generation: u64,
        speculative: bool,
    ) -> Result<Trial, Pressure> {
        let Some(bank) = self.banks.get(&format) else {
            self.stats.refusals = self.stats.refusals.saturating_add(1);
            return Err(self.pressure());
        };
        let mut union: Vec<BrickKey> = keys.to_vec();
        union.sort_unstable();
        union.dedup();
        let mut upload = Vec::new();
        let mut reused = Vec::new();
        for key in &union {
            match self.cells.get(key) {
                Some(cell) if cell.format == format && cell.generation == generation => {
                    reused.push(*key);
                }
                _ => upload.push(*key),
            }
        }
        let required = upload.len();
        let free = bank
            .capacity
            .saturating_sub(bank.committed)
            .saturating_sub(bank.retiring);
        let mut grown = None;
        if required > usize::try_from(free).unwrap_or(usize::MAX) {
            if !speculative {
                let needed = bank
                    .committed
                    .saturating_add(bank.retiring)
                    .saturating_add(u32::try_from(required).unwrap_or(u32::MAX));
                grown = self.grow_capacity(format, needed);
            }
            let slots =
                free + grown.map_or(0, |(_, capacity)| capacity.saturating_sub(bank.capacity));
            if required > usize::try_from(slots).unwrap_or(usize::MAX) {
                self.stats.refusals = self.stats.refusals.saturating_add(1);
                return Err(self.pressure());
            }
        }
        // Assign a cell index to every upload from settled retired slots and
        // never-used indices, in key order.
        let capacity = grown.map_or(bank.capacity, |(_, capacity)| capacity);
        let mut next = bank.next_index;
        let mut free_indices = bank.free.iter().copied();
        let mut upload_indices = Vec::with_capacity(upload.len());
        for _ in 0..upload.len() {
            let index = match free_indices.next() {
                Some(index) => index,
                None => {
                    let index = next;
                    next = next.saturating_add(1);
                    index
                }
            };
            if index >= capacity {
                self.stats.refusals = self.stats.refusals.saturating_add(1);
                return Err(self.pressure());
            }
            upload_indices.push(index);
        }
        let upload: Vec<(BrickKey, u32)> = upload.into_iter().zip(upload_indices).collect();
        for key in &union {
            *self.pins.entry(*key).or_insert(0) += 1;
        }
        Ok(Trial {
            format,
            upload,
            reused,
            grown,
            generation,
            speculative,
            pins: union,
        })
    }

    /// Commit a trial. The pins stay until the row unbinds or releases them.
    pub fn commit(&mut self, trial: Trial) {
        let used_at = self.tick();
        let Some(bank) = self.banks.get_mut(&trial.format) else {
            self.rollback_pins(&trial.pins);
            return;
        };
        let cell = trial.format.cell_bytes();
        if let Some((cells, capacity)) = trial.grown {
            let old = bank.capacity;
            bank.cells = cells;
            bank.capacity = capacity;
            bank.allocated_bytes = usize::try_from(capacity)
                .unwrap_or(usize::MAX)
                .saturating_mul(cell);
            self.retiring_bytes = self.retiring_bytes.saturating_add(
                usize::try_from(old)
                    .unwrap_or(usize::MAX)
                    .saturating_mul(cell),
            );
        }
        let upload_len = trial.upload.len();
        let mut next = bank.next_index;
        for (key, index) in trial.upload {
            // A free slot is only handed out once. `begin` reads the free
            // list to assign indices, so the commit drains exactly the
            // indices it assigned. A rollback never drains, because it
            // leaves the free list untouched.
            if let Some(position) = bank.free.iter().position(|slot| *slot == index) {
                bank.free.swap_remove(position);
            }
            if let Some(previous) = self.cells.remove(&key) {
                bank.committed = bank.committed.saturating_sub(1);
                bank.retiring = bank.retiring.saturating_add(1);
                bank.retiring_indices.push(previous.index);
            }
            self.cells.insert(
                key,
                CellRecord {
                    index,
                    format: trial.format,
                    generation: trial.generation,
                    speculative: trial.speculative,
                    used_at,
                },
            );
            if trial.speculative {
                self.stats.speculative_admissions =
                    self.stats.speculative_admissions.saturating_add(1);
            }
            bank.committed = bank.committed.saturating_add(1);
            next = next.max(index.saturating_add(1));
        }
        bank.next_index = next;
        for key in &trial.reused {
            if let Some(cell) = self.cells.get_mut(key) {
                cell.used_at = used_at;
            }
        }
        self.stats.admissions = self
            .stats
            .admissions
            .saturating_add(u64::try_from(upload_len).unwrap_or(u64::MAX));
        self.note_peak();
    }

    /// Abandon a trial. Only the pins it added are released.
    pub fn rollback(&mut self, trial: Trial) {
        self.rollback_pins(&trial.pins);
    }

    fn rollback_pins(&mut self, pins: &[BrickKey]) {
        for key in pins {
            if let Some(count) = self.pins.get_mut(key) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    self.pins.remove(key);
                }
            }
        }
    }

    /// Record queue safety. Retired slots become reusable and the old atlas
    /// capacity a growth replaced stops being charged.
    pub fn settle(&mut self) {
        for bank in self.banks.values_mut() {
            if bank.retiring > 0 {
                let retired = bank.retiring;
                bank.free.append(&mut bank.retiring_indices);
                bank.retiring = 0;
                self.stats.retired = self.stats.retired.saturating_add(u64::from(retired));
            }
        }
        self.retiring_bytes = 0;
        self.note_peak();
    }

    /// Release one pin. A row calls this when it stops binding `key`.
    pub fn unpin(&mut self, key: &BrickKey) {
        self.rollback_pins(core::slice::from_ref(key));
    }

    /// Explicitly release one unpinned cell into retirement.
    ///
    /// Returns false when the key is not resident or is pinned.
    pub fn release(&mut self, key: &BrickKey) -> bool {
        self.take_cell(key, false)
    }

    /// Evict one unpinned cell under pressure into retirement.
    ///
    /// Returns false when the key is not resident or is pinned.
    pub fn evict(&mut self, key: &BrickKey) -> bool {
        self.take_cell(key, true)
    }

    fn take_cell(&mut self, key: &BrickKey, eviction: bool) -> bool {
        if self.pinned(key) > 0 {
            return false;
        }
        let Some(cell) = self.cells.remove(key) else {
            return false;
        };
        if cell.speculative {
            self.stats.speculative_releases = self.stats.speculative_releases.saturating_add(1);
        }
        if let Some(bank) = self.banks.get_mut(&cell.format) {
            bank.committed = bank.committed.saturating_sub(1);
            bank.retiring = bank.retiring.saturating_add(1);
            bank.retiring_indices.push(cell.index);
        }
        if eviction {
            self.stats.evictions = self.stats.evictions.saturating_add(1);
        } else {
            self.stats.releases = self.stats.releases.saturating_add(1);
        }
        true
    }

    /// Release every unpinned cell of `volume` into retirement.
    pub fn release_volume(&mut self, volume: VolumeId) -> usize {
        self.release_volume_cells(volume, None)
    }

    /// Retire the unpinned cells for one timepoint without retiring other times.
    pub fn release_timepoint(&mut self, volume: VolumeId, time: u32) -> usize {
        self.release_volume_cells(volume, Some(time))
    }

    fn release_volume_cells(&mut self, volume: VolumeId, time: Option<u32>) -> usize {
        let keys: Vec<BrickKey> = self
            .cells
            .keys()
            .filter(|key| key.volume == volume && time.is_none_or(|time| key.time == time))
            .copied()
            .collect();
        let mut released = 0;
        for key in keys {
            if self.release(&key) {
                released += 1;
            }
        }
        released
    }

    /// The least-recently-used unpinned keys of `format`, oldest first, with
    /// `BrickKey` order breaking a use tick tie.
    pub fn lru_unpinned(&self, format: AtlasFormat, limit: usize) -> Vec<BrickKey> {
        let mut candidates: Vec<(u64, BrickKey, bool)> = self
            .cells
            .iter()
            .filter(|(key, cell)| cell.format == format && self.pinned(key) == 0)
            .map(|(key, cell)| (cell.used_at, *key, cell.speculative))
            .collect();
        candidates.sort_by(|left, right| {
            left.2
                .cmp(&right.2)
                .reverse()
                .then(left.0.cmp(&right.0))
                .then(left.1.cmp(&right.1))
        });
        candidates
            .into_iter()
            .take(limit)
            .map(|(_, key, _)| key)
            .collect()
    }

    /// Drop every bank and cell for a device rebuild.
    pub fn clear(&mut self) {
        self.banks.clear();
        self.cells.clear();
        self.pins.clear();
        self.indirections.clear();
        self.reserve_bytes = 0;
        self.max_cell_bytes = 0;
        self.retiring_bytes = 0;
    }

    fn grow_capacity(&self, format: AtlasFormat, needed: u32) -> Option<([u32; 3], u32)> {
        let bank = self.banks.get(&format)?;
        let cell = format.cell_bytes();
        let max = self.max_cells(format);
        if max < needed {
            return None;
        }
        // Doubling is optional headroom, never a reason to refuse an exact
        // fit. `used` carries the old bank capacity, and a commit replaces
        // it with the new capacity while adding the old back as retiring,
        // so the charge after growth is `used + new * cell`. The bytes left
        // after every existing allocation, the old and retiring atlases
        // included, bound the new capacity.
        let remaining = self.config.budget.saturating_sub(self.used());
        let affordable = u32::try_from(remaining / cell).unwrap_or(u32::MAX);
        let doubled = bank.capacity.saturating_mul(2).max(needed);
        let target = doubled.min(affordable).min(max);
        if target < needed {
            return None;
        }
        let (mut cells, mut capacity) = pack_fit(target, format.cell_edge(), bank.max_dim)?;
        if capacity < needed {
            // The doubled target can be unrepresentable on a small device
            // bank, for example five cells on a four-per-axis bank. Round up
            // to the smallest grid that holds the mandatory union when the
            // bytes left afford it, so a prime demand is not refused for a
            // packing gap.
            let (up_cells, up_capacity) = pack_at_least(needed, format.cell_edge(), bank.max_dim)?;
            if up_capacity > affordable {
                return None;
            }
            cells = up_cells;
            capacity = up_capacity;
        }
        if capacity < needed {
            return None;
        }
        Some((cells, capacity))
    }

    fn tick(&mut self) -> u64 {
        self.clock = self.clock.wrapping_add(1);
        self.clock
    }

    fn note_peak(&mut self) {
        let used = self.used();
        if used > self.stats.peak_used {
            self.stats.peak_used = used;
        }
    }
}

/// The smallest packed cell grid whose product is at least `capacity`.
fn pack_at_least(capacity: u32, edge: u32, max_dim: u32) -> Option<([u32; 3], u32)> {
    if capacity == 0 {
        return Some(([0, 0, 0], 0));
    }
    let per_axis = max_dim / edge;
    if per_axis == 0 {
        return None;
    }
    let mut best: Option<([u32; 3], u32)> = None;
    for x in 1..=per_axis {
        let rest = capacity.div_ceil(x);
        let upper = per_axis.min(rest);
        for y in 1..=upper {
            let z = rest.div_ceil(y);
            if z > per_axis {
                continue;
            }
            let total = x.saturating_mul(y).saturating_mul(z);
            if total < capacity {
                continue;
            }
            if total == capacity {
                return Some(([x, y, z], total));
            }
            let better = match best {
                None => true,
                Some((_, current)) => total < current,
            };
            if better {
                best = Some(([x, y, z], total));
            }
        }
    }
    best
}

/// The largest packed cell grid whose product is at most `capacity`.
fn pack_fit(capacity: u32, edge: u32, max_dim: u32) -> Option<([u32; 3], u32)> {
    if capacity == 0 {
        return Some(([0, 0, 0], 0));
    }
    let per_axis = max_dim / edge;
    if per_axis == 0 {
        return None;
    }
    let cap = capacity.min(per_axis.saturating_mul(per_axis).saturating_mul(per_axis));
    let mut best = ([0u32; 3], 0u32);
    for x in 1..=per_axis {
        let rest = cap / x;
        if rest == 0 {
            continue;
        }
        let upper = per_axis.min(rest);
        for y in (1..=upper).rev() {
            // Clamp the third axis to the device limit instead of skipping
            // the row. A clamped grid still fits `cap`, because `rest / y`
            // exceeding the limit means the product stays below the limit's
            // cube, and it keeps the true maximum reachable.
            let z = (rest / y).min(per_axis);
            let total = x.saturating_mul(y).saturating_mul(z);
            if total <= cap && total > best.1 {
                best = ([x, y, z], total);
            }
        }
    }
    if best.1 == 0 { None } else { Some(best) }
}
