//! 4-connected livewire over a caller-supplied cost grid.
//!
//! The path cost is the sum of the costs of the pixels entered. The start
//! pixel adds nothing. `z` is ignored and every returned point stores 0.
//! The mask marks visited pixels and does not fill an interior. The rules
//! are the local plan in `.claude/plans/F-077-design.md`. The HLD names
//! interactive segmentation and does not define this cost.
//!
//! F-263 phase 1 adds the reference's own cost and its 8-connected
//! search, `livewire_costs` and the [`LivewireField`] it returns. The
//! cost is the pinned `LivewireScissors.js` 123 to 278 transcription in
//! `.claude/plans/F-263-design.md`: the gradient term `1 - g/gmax` with
//! the frame's own maximum, the 5 by 5 Laplace kernel threshold flag
//! against 0.33, the crossed-unit-gradient direction term, and the total
//! `0.43 * gradient + 0.43 * laplace + 0.11 * direction`. The search is
//! Dijkstra over the caller's padded window with an indexed binary heap,
//! strict improvement and 8-connected steps, and it settles the whole
//! window so a click can snap through `findMinNearby`'s formula against
//! the settled field. [`livewire_path`] keeps its F-077 contract
//! unchanged; the two searches are siblings, not one function.

use alloc::vec::Vec;

use glam::DVec2;
use ocelli_core::Pt;

use crate::GeomError;

/// Column `x` and row `y` as a finite integer strictly inside `limit`.
///
/// Every `u32` is an exact `f64`, so a value past the last legal index is
/// outside the grid. Negative zero is the integer 0. The index is the bits
/// of that integer, which avoids a cast.
fn integer_index(value: f64, limit: u32) -> Result<u32, GeomError> {
    if !value.is_finite() {
        return Err(GeomError::Frame);
    }
    // Adding positive zero changes only the sign of zero.
    let value = value + 0.0;
    if value.total_cmp(&0.0).is_lt() {
        return Err(GeomError::Degenerate);
    }
    let truncated = DVec2::new(value, 0.0).trunc().x;
    if truncated.total_cmp(&value).is_ne() {
        return Err(GeomError::Degenerate);
    }
    if limit == 0 {
        return Err(GeomError::Degenerate);
    }
    let last = f64::from(limit - 1);
    if value.total_cmp(&last).is_gt() {
        return Err(GeomError::Degenerate);
    }
    let mut remaining = value;
    let mut index = 0_u32;
    for bit in (0_u32..32).rev() {
        let place = f64::from(1_u32 << bit);
        if remaining.total_cmp(&place).is_ge() {
            remaining -= place;
            index |= 1_u32 << bit;
        }
    }
    if remaining.total_cmp(&0.0).is_ne() {
        return Err(GeomError::Degenerate);
    }
    Ok(index)
}

fn usize_from_u32(value: u32) -> Result<usize, GeomError> {
    usize::try_from(value).map_err(|_| GeomError::Degenerate)
}

fn cell_count(width: u32, height: u32) -> Result<usize, GeomError> {
    if width == 0 || height == 0 {
        return Err(GeomError::Degenerate);
    }
    let width_us = usize_from_u32(width)?;
    let height_us = usize_from_u32(height)?;
    width_us.checked_mul(height_us).ok_or(GeomError::Degenerate)
}

fn flat_index(x: u32, y: u32, width: u32) -> Result<usize, GeomError> {
    let x_us = usize_from_u32(x)?;
    let y_us = usize_from_u32(y)?;
    let width_us = usize_from_u32(width)?;
    y_us.checked_mul(width_us)
        .and_then(|row| row.checked_add(x_us))
        .ok_or(GeomError::Degenerate)
}

fn point_from_index<S>(index: usize, width: u32) -> Result<Pt<S>, GeomError> {
    let width_us = usize_from_u32(width)?;
    if width_us == 0 {
        return Err(GeomError::Degenerate);
    }
    let x_us = index % width_us;
    let y_us = index / width_us;
    let Ok(x) = u32::try_from(x_us) else {
        return Err(GeomError::Degenerate);
    };
    let Ok(y) = u32::try_from(y_us) else {
        return Err(GeomError::Degenerate);
    };
    Ok(Pt::new(f64::from(x), f64::from(y), 0.0))
}

fn validate_costs(costs: &[f64], cells: usize) -> Result<(), GeomError> {
    if costs.len() != cells {
        return Err(GeomError::Degenerate);
    }
    for &cost in costs {
        if !cost.is_finite() {
            return Err(GeomError::Frame);
        }
        if cost < 0.0 {
            return Err(GeomError::Degenerate);
        }
    }
    Ok(())
}

/// Open-set order. Smaller cost first, and the lower index on an equal cost.
struct Rank {
    cost: f64,
    index: usize,
}

impl PartialEq for Rank {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == core::cmp::Ordering::Equal
    }
}

impl Eq for Rank {}

impl PartialOrd for Rank {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Rank {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| other.index.cmp(&self.index))
    }
}

/// The buffers one search owns. Grouped so a neighbor step does not take
/// each of them as its own argument.
struct Wave<'a> {
    costs: &'a [f64],
    distance: &'a mut [f64],
    parent: &'a mut [Option<usize>],
    settled: &'a [bool],
    open: &'a mut alloc::collections::BinaryHeap<Rank>,
}

/// Enter `neighbor`. A candidate replaces the stored cost only when it is
/// strictly smaller. An equal cost keeps the parent already stored.
fn relax(wave: &mut Wave<'_>, current: usize, neighbor: usize) -> Result<(), GeomError> {
    if wave.settled.get(neighbor).copied() == Some(true) {
        return Ok(());
    }
    let Some(step) = wave.costs.get(neighbor).copied() else {
        return Err(GeomError::Degenerate);
    };
    let Some(current_dist) = wave.distance.get(current).copied() else {
        return Err(GeomError::Degenerate);
    };
    let candidate = current_dist + step;
    if !candidate.is_finite() {
        return Err(GeomError::Frame);
    }
    let Some(known) = wave.distance.get(neighbor).copied() else {
        return Err(GeomError::Degenerate);
    };
    if !candidate.total_cmp(&known).is_lt() {
        return Ok(());
    }
    let Some(slot) = wave.distance.get_mut(neighbor) else {
        return Err(GeomError::Degenerate);
    };
    *slot = candidate;
    let Some(slot) = wave.parent.get_mut(neighbor) else {
        return Err(GeomError::Degenerate);
    };
    *slot = Some(current);
    wave.open.push(Rank {
        cost: candidate,
        index: neighbor,
    });
    Ok(())
}

fn relax_neighbours(
    wave: &mut Wave<'_>,
    current: usize,
    width: u32,
    cells: usize,
) -> Result<(), GeomError> {
    let width_us = usize_from_u32(width)?;
    if width_us == 0 {
        return Err(GeomError::Degenerate);
    }
    let x = current % width_us;
    let y = current / width_us;
    if x > 0 {
        relax(wave, current, current - 1)?;
    }
    if x + 1 < width_us {
        relax(wave, current, current + 1)?;
    }
    if y > 0 {
        let above = current.checked_sub(width_us).ok_or(GeomError::Degenerate)?;
        relax(wave, current, above)?;
    }
    if let Some(below) = current.checked_add(width_us)
        && below < cells
    {
        relax(wave, current, below)?;
    }
    Ok(())
}

fn assemble_path<S>(
    parent: &[Option<usize>],
    goal: usize,
    start: usize,
    width: u32,
    cells: usize,
) -> Result<Vec<Pt<S>>, GeomError> {
    let mut chain = Vec::new();
    let mut cursor = Some(goal);
    let mut guard = cells;
    while let Some(index) = cursor {
        if guard == 0 {
            return Err(GeomError::Degenerate);
        }
        guard -= 1;
        chain.push(index);
        let Some(next) = parent.get(index).copied() else {
            return Err(GeomError::Degenerate);
        };
        if next == Some(index) {
            return Err(GeomError::Degenerate);
        }
        cursor = next;
    }
    chain.reverse();
    if chain.first().copied() != Some(start) {
        return Err(GeomError::Degenerate);
    }
    let mut path = Vec::new();
    for index in chain {
        path.push(point_from_index(index, width)?);
    }
    Ok(path)
}

fn search<S>(
    costs: &[f64],
    width: u32,
    start: usize,
    goal: usize,
    cells: usize,
) -> Result<Vec<Pt<S>>, GeomError> {
    let mut distance = alloc::vec![f64::INFINITY; cells];
    let mut parent: Vec<Option<usize>> = alloc::vec![None; cells];
    let mut settled = alloc::vec![false; cells];
    let Some(origin) = distance.get_mut(start) else {
        return Err(GeomError::Degenerate);
    };
    *origin = 0.0;
    let mut open = alloc::collections::BinaryHeap::new();
    open.push(Rank {
        cost: 0.0,
        index: start,
    });
    // Each cell is entered from at most four neighbors, and each entry is
    // popped once. The bound stops a broken open set from looping.
    let mut guard = cells.saturating_mul(4).saturating_add(1);
    while let Some(Rank {
        cost,
        index: current,
    }) = open.pop()
    {
        if guard == 0 {
            break;
        }
        guard -= 1;
        let Some(already) = settled.get(current).copied() else {
            return Err(GeomError::Degenerate);
        };
        if already {
            continue;
        }
        let Some(known) = distance.get(current).copied() else {
            return Err(GeomError::Degenerate);
        };
        if known.total_cmp(&cost).is_ne() {
            continue;
        }
        let Some(flag) = settled.get_mut(current) else {
            return Err(GeomError::Degenerate);
        };
        *flag = true;
        if current == goal {
            break;
        }
        relax_neighbours(
            &mut Wave {
                costs,
                distance: &mut distance,
                parent: &mut parent,
                settled: &settled,
                open: &mut open,
            },
            current,
            width,
            cells,
        )?;
    }
    let Some(goal_dist) = distance.get(goal).copied() else {
        return Err(GeomError::Degenerate);
    };
    if !goal_dist.is_finite() {
        return Err(GeomError::Degenerate);
    }
    assemble_path(&parent, goal, start, width, cells)
}

/// One 4-connected path from `start` to `goal`.
///
/// `costs` is row-major, one finite non-negative value per pixel. `x` and
/// `y` are pixel indices. `z` is ignored.
///
/// # Errors
///
/// [`GeomError::Frame`] when a cost or an index is non-finite.
/// [`GeomError::Degenerate`] when a dimension is 0, the buffer length does
/// not match, a cost is negative, or an index is not an in-range integer.
/// A start that equals the goal is one point, not an error.
pub fn livewire_path<S>(
    costs: &[f64],
    width: u32,
    height: u32,
    start: Pt<S>,
    goal: Pt<S>,
) -> Result<Vec<Pt<S>>, GeomError> {
    let cells = cell_count(width, height)?;
    validate_costs(costs, cells)?;
    let start_x = integer_index(start.x, width)?;
    let start_y = integer_index(start.y, height)?;
    let goal_x = integer_index(goal.x, width)?;
    let goal_y = integer_index(goal.y, height)?;
    if start_x == goal_x && start_y == goal_y {
        return Ok(alloc::vec![Pt::new(
            f64::from(start_x),
            f64::from(start_y),
            0.0,
        )]);
    }
    let start_index = flat_index(start_x, start_y, width)?;
    let goal_index = flat_index(goal_x, goal_y, width)?;
    search(costs, width, start_index, goal_index, cells)
}

/// One byte per pixel. A visited path pixel is 1 and every other pixel is 0.
///
/// The interior is not filled. An empty path is refused and no mask is
/// returned.
///
/// # Errors
///
/// [`GeomError::Frame`] when a path index is non-finite.
/// [`GeomError::Degenerate`] when the path is empty, a dimension is 0, or a
/// path pixel is outside the grid.
pub fn livewire_mask<S>(width: u32, height: u32, path: &[Pt<S>]) -> Result<Vec<u8>, GeomError> {
    if path.is_empty() {
        return Err(GeomError::Degenerate);
    }
    let cells = cell_count(width, height)?;
    let mut indices = Vec::new();
    for point in path {
        let x = integer_index(point.x, width)?;
        let y = integer_index(point.y, height)?;
        indices.push(flat_index(x, y, width)?);
    }
    let mut mask = alloc::vec![0u8; cells];
    for index in indices {
        let Some(slot) = mask.get_mut(index) else {
            return Err(GeomError::Degenerate);
        };
        *slot = 1;
    }
    Ok(mask)
}

/// The bytes one padded search window may keep, `128 MiB`, the bound
/// `measure.rs` 32 to 34 records for one request's samples.
pub const LIVEWIRE_BYTE_CAP: u64 = 128 * 1024 * 1024;

/// The padded window one reference-cost search runs over.
///
/// `width` and `height` are the search cells, the anchors' bounding box
/// grown by the route's 32-pixel padding. `origin_x` and `origin_y`
/// place that box's first cell in frame pixels. `gmax` is the frame's
/// maximum gradient magnitude, `LivewireScissors.js` 176, which the
/// route streams over the whole frame before the window is built,
/// because S2 rules that `gmax` is the frame's maximum and not the
/// window's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LivewireWindow {
    /// Search cells across.
    pub width: u32,
    /// Search cells down.
    pub height: u32,
    /// The window's first column in frame pixels.
    pub origin_x: u32,
    /// The window's first row in frame pixels.
    pub origin_y: u32,
    /// The frame's columns.
    pub frame_width: u32,
    /// The frame's rows.
    pub frame_height: u32,
    /// The frame-wide maximum gradient magnitude. A flat frame passes 0
    /// and every gradient cost answers 1, the named `gmax == 0`
    /// improvement over the reference's NaN, claimed under D14.
    pub gmax: f64,
}

/// The settled cost field one search leaves, with the path and snap
/// reads the route makes on it.
///
/// The buffers are the D3 table's per-cell set: the accumulated `f64`
/// distance, the `Option<usize>` parent, and the indexed heap's slot
/// and entry held only while the search runs. The grey apron stays the
/// caller's. Together with the pre-pass gradient and Laplace arrays the
/// total is the 62 bytes per search cell plus 8 per apron cell the cap
/// formula sums.
pub struct LivewireField {
    width: u32,
    height: u32,
    start_index: usize,
    /// The accumulated f64 cost from the start anchor.
    distance: Vec<f64>,
    parent: Vec<Option<usize>>,
}

impl LivewireField {
    /// The accumulated cost at one cell.
    ///
    /// # Errors
    ///
    /// [`GeomError::Degenerate`] when the point is not an in-range
    /// integer cell of the window.
    pub fn cost<S>(&self, point: Pt<S>) -> Result<f64, GeomError> {
        let x = integer_index(point.x, self.width)?;
        let y = integer_index(point.y, self.height)?;
        let index = flat_index(x, y, self.width)?;
        self.distance
            .get(index)
            .copied()
            .ok_or(GeomError::Degenerate)
    }

    /// `findMinNearby`, `LivewireScissors.js` 51 to 78, against the
    /// settled field.
    ///
    /// The snap point in the `(2 delta + 1)` square around `point`
    /// minimises `0.8 * cost + 0.2 * distanceCost`, where
    /// `distanceCost = 1 - manhattan / delta / 2`, and the initial
    /// minimum is `costs[centre] * 0.8`, so the centre is kept unless a
    /// square point beats it strictly. The iteration runs columns then
    /// rows from the square's top left, x outer and y inner, the
    /// reference's own order, so on an exact score tie the first minimum
    /// in iteration order wins, D4.
    ///
    /// # Errors
    ///
    /// [`GeomError::Degenerate`] when the point is not an in-range
    /// integer cell or `delta` is 0.
    pub fn snap<S>(&self, point: Pt<S>, delta: u32) -> Result<Pt<S>, GeomError> {
        let centre_x = integer_index(point.x, self.width)?;
        let centre_y = integer_index(point.y, self.height)?;
        if delta == 0 {
            return Err(GeomError::Degenerate);
        }
        let centre_index = flat_index(centre_x, centre_y, self.width)?;
        let centre_cost = self
            .distance
            .get(centre_index)
            .copied()
            .ok_or(GeomError::Degenerate)?;
        let mut best_x = centre_x;
        let mut best_y = centre_y;
        let mut best = centre_cost * 0.8;
        let base_x = i64::from(centre_x);
        let base_y = i64::from(centre_y);
        let reach = i64::from(delta);
        let width_i = i64::from(self.width);
        let height_i = i64::from(self.height);
        for offset_x in -reach..=reach {
            let candidate_x = base_x + offset_x;
            if candidate_x < 0 || candidate_x >= width_i {
                continue;
            }
            for offset_y in -reach..=reach {
                let candidate_y = base_y + offset_y;
                if candidate_y < 0 || candidate_y >= height_i {
                    continue;
                }
                let candidate_y = u32::try_from(candidate_y).map_err(|_| GeomError::Degenerate)?;
                let candidate_x = u32::try_from(candidate_x).map_err(|_| GeomError::Degenerate)?;
                let candidate_index = flat_index(candidate_x, candidate_y, self.width)?;
                let cost = self
                    .distance
                    .get(candidate_index)
                    .copied()
                    .ok_or(GeomError::Degenerate)?;
                let manhattan = f64::from(
                    u32::try_from(
                        offset_x
                            .checked_abs()
                            .and_then(|value| value.checked_add(offset_y.checked_abs()?))
                            .ok_or(GeomError::Degenerate)?,
                    )
                    .map_err(|_| GeomError::Degenerate)?,
                );
                let delta_f = f64::from(delta);
                let distance_cost = 1.0 - manhattan / delta_f / 2.0;
                let score = 0.8 * cost + 0.2 * distance_cost;
                if score < best {
                    best = score;
                    best_x = candidate_x;
                    best_y = candidate_y;
                }
            }
        }
        Ok(Pt::new(f64::from(best_x), f64::from(best_y), 0.0))
    }

    /// The path the settled field holds from the search's start anchor
    /// to `goal`, the start included and the cells in walk order.
    ///
    /// # Errors
    ///
    /// [`GeomError::Degenerate`] when `goal` is not an in-range integer
    /// cell, was never reached, or the parent chain does not reach the
    /// start.
    pub fn path_to<S>(&self, goal: Pt<S>) -> Result<Vec<Pt<S>>, GeomError> {
        let goal_x = integer_index(goal.x, self.width)?;
        let goal_y = integer_index(goal.y, self.height)?;
        let goal_index = flat_index(goal_x, goal_y, self.width)?;
        let cells = usize::try_from(u64::from(self.width) * u64::from(self.height))
            .map_err(|_| GeomError::Degenerate)?;
        assemble_path(
            &self.parent,
            goal_index,
            self.start_index,
            self.width,
            cells,
        )
    }
}

/// The indexed binary heap's entry, cost then cell.
type HeapEntry = (f64, u32);

/// One live entry per cell, decrease-key in place.
///
/// The slot holds the entry's position, or `u32::MAX` when the cell is
/// not in the heap, so the heap never grows past the cell count and the
/// D3 accounting holds. Smaller cost first. Where the reference's bucket
/// queue drains an equal rounded priority first in, first out, this
/// heap's sift compares costs alone, so an equal cost follows heap
/// position and no cell-index rule breaks the tie. That is part of the
/// named queue divergence the plan claims under its decision D14,
/// against the reference's 1/256 rounding and FIFO buckets: the
/// P1-AC4 node comparison observed the point sets, the same route on
/// the step edge and no reference route on the flat frame, not the
/// queue order itself.
struct IndexedHeap {
    entries: Vec<HeapEntry>,
    slots: Vec<u32>,
}

impl IndexedHeap {
    fn new(cells: usize) -> Result<Self, GeomError> {
        Ok(Self {
            entries: Vec::with_capacity(cells),
            slots: alloc::vec![u32::MAX; cells],
        })
    }

    fn contains(&self, cell: usize) -> Result<bool, GeomError> {
        let slot = self.slots.get(cell).copied().ok_or(GeomError::Degenerate)?;
        Ok(slot != u32::MAX)
    }

    fn push(&mut self, cell: usize, cost: f64) -> Result<(), GeomError> {
        if self.contains(cell)? {
            return Err(GeomError::Degenerate);
        }
        let cell_u = u32::try_from(cell).map_err(|_| GeomError::Degenerate)?;
        self.entries.push((cost, cell_u));
        let position = self
            .entries
            .len()
            .checked_sub(1)
            .ok_or(GeomError::Degenerate)?;
        let position_u = u32::try_from(position).map_err(|_| GeomError::Degenerate)?;
        if let Some(slot) = self.slots.get_mut(cell) {
            *slot = position_u;
        } else {
            return Err(GeomError::Degenerate);
        }
        self.sift_up(position)
    }

    fn decrease(&mut self, cell: usize, cost: f64) -> Result<(), GeomError> {
        let slot = self.slots.get(cell).copied().ok_or(GeomError::Degenerate)?;
        if slot == u32::MAX {
            return Err(GeomError::Degenerate);
        }
        let position = usize::try_from(slot).map_err(|_| GeomError::Degenerate)?;
        let Some(entry) = self.entries.get_mut(position) else {
            return Err(GeomError::Degenerate);
        };
        entry.0 = cost;
        self.sift_up(position)
    }

    fn pop(&mut self) -> Result<Option<HeapEntry>, GeomError> {
        let Some(root) = self.entries.first().copied() else {
            return Ok(None);
        };
        let root_cell = usize::try_from(root.1).map_err(|_| GeomError::Degenerate)?;
        let last = self
            .entries
            .len()
            .checked_sub(1)
            .ok_or(GeomError::Degenerate)?;
        if let Some(slot) = self.slots.get_mut(root_cell) {
            *slot = u32::MAX;
        }
        if last == 0 {
            self.entries.clear();
            return Ok(Some(root));
        }
        let Some(moved) = self.entries.get(last).copied() else {
            return Err(GeomError::Degenerate);
        };
        self.entries.pop();
        let moved_cell = usize::try_from(moved.1).map_err(|_| GeomError::Degenerate)?;
        if let Some(entry) = self.entries.get_mut(0) {
            *entry = moved;
        } else {
            return Err(GeomError::Degenerate);
        }
        if let Some(slot) = self.slots.get_mut(moved_cell) {
            *slot = 0;
        }
        self.sift_down(0)?;
        Ok(Some(root))
    }

    fn swap(&mut self, first: usize, second: usize) -> Result<(), GeomError> {
        let Some(a) = self.entries.get(first).copied() else {
            return Err(GeomError::Degenerate);
        };
        let Some(b) = self.entries.get(second).copied() else {
            return Err(GeomError::Degenerate);
        };
        if let Some(entry) = self.entries.get_mut(first) {
            *entry = b;
        }
        if let Some(entry) = self.entries.get_mut(second) {
            *entry = a;
        }
        let a_cell = usize::try_from(a.1).map_err(|_| GeomError::Degenerate)?;
        let b_cell = usize::try_from(b.1).map_err(|_| GeomError::Degenerate)?;
        if let Some(slot) = self.slots.get_mut(a_cell) {
            *slot = u32::try_from(second).map_err(|_| GeomError::Degenerate)?;
        }
        if let Some(slot) = self.slots.get_mut(b_cell) {
            *slot = u32::try_from(first).map_err(|_| GeomError::Degenerate)?;
        }
        Ok(())
    }

    fn sift_up(&mut self, from: usize) -> Result<(), GeomError> {
        let mut child = from;
        while child > 0 {
            let parent = (child - 1) / 2;
            let Some(child_entry) = self.entries.get(child).copied() else {
                return Err(GeomError::Degenerate);
            };
            let Some(parent_entry) = self.entries.get(parent).copied() else {
                return Err(GeomError::Degenerate);
            };
            if child_entry.0 < parent_entry.0 {
                self.swap(child, parent)?;
                child = parent;
            } else {
                return Ok(());
            }
        }
        Ok(())
    }

    fn sift_down(&mut self, from: usize) -> Result<(), GeomError> {
        let mut parent = from;
        loop {
            let left = parent
                .checked_mul(2)
                .and_then(|value| value.checked_add(1))
                .ok_or(GeomError::Degenerate)?;
            let right = left.checked_add(1).ok_or(GeomError::Degenerate)?;
            let mut smallest = parent;
            if let Some(entry) = self.entries.get(left)
                && let Some(current) = self.entries.get(smallest)
                && entry.0 < current.0
            {
                smallest = left;
            }
            if let Some(entry) = self.entries.get(right)
                && let Some(current) = self.entries.get(smallest)
                && entry.0 < current.0
            {
                smallest = right;
            }
            if smallest == parent {
                return Ok(());
            }
            self.swap(parent, smallest)?;
            parent = smallest;
        }
    }
}

/// `2 / (3 * PI)`, `LivewireScissors.js` 5.
const TWO_THIRD_PI: f64 = 2.0 / (3.0 * core::f64::consts::PI);

/// The bytes the D3 table sums for one window: `62` per search cell plus
/// `8` per apron cell the caller's grey adds beyond the search cells.
fn cap_bytes(width: u64, height: u64) -> Option<u64> {
    let cells = width.checked_mul(height)?;
    let search = cells.checked_mul(62)?;
    let padded = (width + 4).checked_mul(height + 4)?;
    let apron = padded.checked_sub(cells)?.checked_mul(8)?;
    search.checked_add(apron)
}

/// One frame-pixel grey read through the two-pixel apron.
///
/// `grey` is the apron-inclusive buffer, `stride = width + 4`, and
/// `grey[(y + 2) * stride + (x + 2)]` is the search cell `(x, y)`. A
/// read that lands outside the frame refuses, because every rule that
/// would read there, the difference arms of `LivewireScissors.js` 126
/// to 128 and 137 to 139 and the two-pixel Laplace border of 193 to
/// 203, applies first and keeps the read inside the frame.
struct Apron<'a> {
    grey: &'a [f64],
    stride: u32,
    origin_x: u32,
    origin_y: u32,
    frame_width: u32,
    frame_height: u32,
}

impl Apron<'_> {
    fn value(&self, frame_x: u32, frame_y: u32) -> Result<f64, GeomError> {
        if frame_x >= self.frame_width || frame_y >= self.frame_height {
            return Err(GeomError::Frame);
        }
        let local_x = i64::from(frame_x) - i64::from(self.origin_x) + 2;
        let local_y = i64::from(frame_y) - i64::from(self.origin_y) + 2;
        let stride = i64::from(self.stride);
        let index = local_y
            .checked_mul(stride)
            .and_then(|row| row.checked_add(local_x))
            .ok_or(GeomError::Frame)?;
        let index = usize::try_from(index).map_err(|_| GeomError::Frame)?;
        self.grey.get(index).copied().ok_or(GeomError::Frame)
    }
}

/// `x + 1`, refused at the `u32` edge instead of wrapping.
fn one_more(value: u32) -> Result<u32, GeomError> {
    value.checked_add(1).ok_or(GeomError::Frame)
}

/// `x - 1`, refused at the `u32` edge instead of wrapping.
fn one_less(value: u32) -> Result<u32, GeomError> {
    value.checked_sub(1).ok_or(GeomError::Degenerate)
}

/// `_getDeltaX`, `LivewireScissors.js` 123 to 128: the next column
/// minus this one, a backward difference at the frame's right edge.
fn delta_x(apron: &Apron<'_>, frame_x: u32, frame_y: u32) -> Result<f64, GeomError> {
    if one_more(frame_x)? == apron.frame_width {
        let current = apron.value(frame_x, frame_y)?;
        let before = apron.value(one_less(frame_x)?, frame_y)?;
        Ok(current - before)
    } else {
        let next = apron.value(one_more(frame_x)?, frame_y)?;
        let current = apron.value(frame_x, frame_y)?;
        Ok(next - current)
    }
}

/// `_getDeltaY`, 135 to 139: this row minus the next, the negative of a
/// forward difference, and at the frame's bottom edge the row above
/// minus this row.
fn delta_y(apron: &Apron<'_>, frame_x: u32, frame_y: u32) -> Result<f64, GeomError> {
    if one_more(frame_y)? == apron.frame_height {
        let above = apron.value(frame_x, one_less(frame_y)?)?;
        let current = apron.value(frame_x, frame_y)?;
        Ok(above - current)
    } else {
        let current = apron.value(frame_x, frame_y)?;
        let below = apron.value(frame_x, one_more(frame_y)?)?;
        Ok(current - below)
    }
}

/// The gradient magnitude of one frame pixel, the root sum of squares
/// of the transcribed differences.
fn gradient_magnitude(apron: &Apron<'_>, frame_x: u32, frame_y: u32) -> Result<f64, GeomError> {
    let dx = delta_x(apron, frame_x, frame_y)?;
    let dy = delta_y(apron, frame_x, frame_y)?;
    // `f64::sqrt` is not in `core` for this `no_std` crate. glam's libm
    // backend is the one math policy `measure.rs` `span_length` records,
    // and `length` is `sqrt(dx * dx + dy * dy)` itself.
    let magnitude = DVec2::new(dx, dy).length();
    if magnitude.is_finite() {
        Ok(magnitude)
    } else {
        Err(GeomError::Frame)
    }
}

/// The stored gradient cost of one frame pixel.
///
/// `gmax == 0` makes the quotient 0 and the cost 1 everywhere, the named
/// improvement over the reference's `1 - 0/0` NaN, claimed under D14 and
/// cited by P1-AC4. The frame edge copies of `LivewireScissors.js` 179
/// and 182 to 184 are the recursions, each reaching a computed cell
/// within one step. A frame pixel the window does not hold, which only
/// those copies can ask for at a one-cell window against the frame
/// edge, computes its own cost instead of reading the array.
fn gradient_cost(
    apron: &Apron<'_>,
    costs: &CellCosts,
    window: &LivewireWindow,
    frame_x: u32,
    frame_y: u32,
) -> Result<f64, GeomError> {
    if one_more(frame_y)? == window.frame_height {
        if window.frame_height < 2 {
            return Err(GeomError::Degenerate);
        }
        return gradient_cost(apron, costs, window, frame_x, one_less(frame_y)?);
    }
    if one_more(frame_x)? == window.frame_width {
        if window.frame_width < 2 {
            return Err(GeomError::Degenerate);
        }
        return gradient_cost(apron, costs, window, one_less(frame_x)?, frame_y);
    }
    let local_x = u64::from(frame_x).checked_sub(u64::from(window.origin_x));
    let local_y = u64::from(frame_y).checked_sub(u64::from(window.origin_y));
    let index = match (local_x, local_y) {
        (Some(x), Some(y)) if x < u64::from(window.width) && y < u64::from(window.height) => {
            usize::try_from(y * u64::from(window.width) + x).map_err(|_| GeomError::Degenerate)?
        }
        _ => {
            let magnitude = gradient_magnitude(apron, frame_x, frame_y)?;
            let quotient = if window.gmax.total_cmp(&0.0).is_eq() {
                0.0
            } else {
                magnitude / window.gmax
            };
            let stored = 1.0 - quotient;
            if stored.is_finite() {
                return Ok(stored);
            }
            return Err(GeomError::Frame);
        }
    };
    costs
        .gradient
        .get(index)
        .copied()
        .ok_or(GeomError::Degenerate)
}

/// The Laplace kernel threshold flag of one frame pixel.
///
/// The two-pixel frame border is 1, `LivewireScissors.js` 193 to 203,
/// and the kernel of 398 to 418 reads only inside it. The flag is 0 when
/// the kernel exceeds 0.33, else 1, the reference's own comparison at
/// 452.
fn laplace_flag(apron: &Apron<'_>, frame_x: u32, frame_y: u32) -> Result<u8, GeomError> {
    let two = 2_u32;
    let right_edge = one_more(one_more(frame_x)?)?;
    let bottom_edge = one_more(one_more(frame_y)?)?;
    if frame_x < two
        || frame_y < two
        || right_edge >= apron.frame_width
        || bottom_edge >= apron.frame_height
    {
        return Ok(1);
    }
    let p02 = apron.value(frame_x, frame_y - 2)?;
    let p11 = apron.value(frame_x - 1, frame_y - 1)?;
    let p12 = apron.value(frame_x, frame_y - 1)?;
    let p13 = apron.value(frame_x + 1, frame_y - 1)?;
    let p20 = apron.value(frame_x - 2, frame_y)?;
    let p21 = apron.value(frame_x - 1, frame_y)?;
    let p22 = apron.value(frame_x, frame_y)?;
    let p23 = apron.value(frame_x + 1, frame_y)?;
    let p24 = apron.value(frame_x + 2, frame_y)?;
    let p31 = apron.value(frame_x - 1, frame_y + 1)?;
    let p32 = apron.value(frame_x, frame_y + 1)?;
    let p33 = apron.value(frame_x + 1, frame_y + 1)?;
    let p42 = apron.value(frame_x, frame_y + 2)?;
    let lap = p02 + p11 + 2.0 * p12 + p13 + p20 + 2.0 * p21 - 16.0 * p22
        + 2.0 * p23
        + p24
        + p31
        + 2.0 * p32
        + p33
        + p42;
    Ok(if lap > 0.33 { 0 } else { 1 })
}

/// The unit gradient of one frame pixel, `_getGradientUnitVector` 228 to
/// 235, the direction term recomputing it per step from grey, the plan's
/// D3 choice against storing two more `f64` per cell.
fn gradient_unit(apron: &Apron<'_>, frame_x: u32, frame_y: u32) -> Result<(f64, f64), GeomError> {
    let dx = delta_x(apron, frame_x, frame_y)?;
    let dy = delta_y(apron, frame_x, frame_y)?;
    // The same glam libm `length` as `gradient_magnitude` above.
    let length = DVec2::new(dx, dy).length().max(1e-100);
    Ok((dx / length, dy / length))
}

/// The reference's `Math.acos`, the angle in `0..=PI`, through glam.
///
/// glam's own angle helpers clamp the cosine before the `acos`, which
/// would answer `0` or `PI` where the reference answers NaN and
/// [`direction_term`] falls back to 1. The identity
/// `acos(z) = atan2(sqrt(1 - z^2), z)` keeps the NaN: `powf` of a
/// negative base is NaN and `atan2` of a NaN is NaN. The square root is
/// `powf(0.5)` through a splat, the mechanism `ocelli-pixel` `icc.rs`
/// records, and the angle is `to_angle`, the mechanism `measure.rs`
/// records. Both are glam's libm backend, the crate's one math policy,
/// because scalar `f64::acos` is not in `core` for this `no_std` crate.
fn acos(value: f64) -> f64 {
    DVec2::new(value, DVec2::splat(1.0 - value * value).powf(0.5).x).to_angle()
}

/// The direction term of `_getGradientDirection`, 237 to 254. The sign
/// flip when `dp < 0` flips both, the diagonal step scales both by
/// `Math.SQRT1_2`, `dq` clamps to `-1..1`, and the NaN fallback of 251
/// to 254 answers 1.
fn direction_term(
    apron: &Apron<'_>,
    from_x: u32,
    from_y: u32,
    to_x: u32,
    to_y: u32,
    diagonal: bool,
) -> Result<f64, GeomError> {
    let (ux_p, uy_p) = gradient_unit(apron, from_x, from_y)?;
    let (ux_q, uy_q) = gradient_unit(apron, to_x, to_y)?;
    let step_x = f64::from(to_x) - f64::from(from_x);
    let step_y = f64::from(to_y) - f64::from(from_y);
    let mut dp = uy_p * step_x - ux_p * step_y;
    let mut dq = uy_q * step_x - ux_q * step_y;
    if dp < 0.0 {
        dp = -dp;
        dq = -dq;
    }
    if diagonal {
        dp *= core::f64::consts::FRAC_1_SQRT_2;
        dq *= core::f64::consts::FRAC_1_SQRT_2;
    }
    // `clamp` and not the max-min chain: JavaScript's `Math.max` and
    // `Math.min` propagate a NaN operand, 249, while `f64::max` and
    // `f64::min` answer the other side, so the chain would rescue a NaN
    // `dq` into `-1.0` where the reference carries it to the non-finite
    // fallback below. For every finite `dq` the two answer identically,
    // so the arithmetic the fixtures pin is unchanged.
    dq = dq.clamp(-1.0, 1.0);
    let direction = TWO_THIRD_PI * (acos(dp.min(1.0)) + acos(dq));
    if direction.is_nan() || !direction.is_finite() {
        return Ok(1.0);
    }
    Ok(direction)
}

/// The step cost of entering `to` from `from`, `_getWeightedDistance`
/// 256 to 278 on the VOI-normalised grey. The gradient term scales by
/// `Math.SQRT1_2` on an axis-aligned step and the direction term by it
/// on a diagonal step, and the total is
/// `0.43 * gradient + 0.43 * laplace + 0.11 * direction`.
fn step_cost(
    apron: &Apron<'_>,
    costs: &CellCosts,
    window: &LivewireWindow,
    from_x: u32,
    from_y: u32,
    to_x: u32,
    to_y: u32,
) -> Result<f64, GeomError> {
    let diagonal = from_x != to_x && from_y != to_y;
    let axis_aligned = from_x == to_x || from_y == to_y;
    let mut gradient = gradient_cost(apron, costs, window, to_x, to_y)?;
    if axis_aligned {
        gradient *= core::f64::consts::FRAC_1_SQRT_2;
    }
    // The stored flag of the D3 table, the value the pre-pass wrote for
    // the same frame pixel, read instead of re-running the 5 by 5
    // kernel per relaxation. `to` is always a window cell, so the local
    // index is in range.
    let local_x = u64::from(to_x)
        .checked_sub(u64::from(window.origin_x))
        .ok_or(GeomError::Degenerate)?;
    let local_y = u64::from(to_y)
        .checked_sub(u64::from(window.origin_y))
        .ok_or(GeomError::Degenerate)?;
    let index = usize::try_from(local_y * u64::from(window.width) + local_x)
        .map_err(|_| GeomError::Degenerate)?;
    let laplace = f64::from(*costs.laplace.get(index).ok_or(GeomError::Degenerate)?);
    let direction = direction_term(apron, from_x, from_y, to_x, to_y, diagonal)?;
    let cost = 0.43 * gradient + 0.43 * laplace + 0.11 * direction;
    if cost.is_finite() {
        Ok(cost)
    } else {
        Err(GeomError::Frame)
    }
}

/// The per-cell gradient costs and Laplace flags of one window, the
/// pre-pass that walks the cells x outer, y inner.
///
/// A window cell whose frame pixel sits on the frame's last row or
/// column computes its own magnitude through the edge arms, where the
/// reference's array holds the copy of its left or upper neighbour at
/// 179 and 182 to 184, N3. The values agree, the backward arm being the
/// left neighbour's forward difference and the bottom arm the row
/// above's, but the step cost never reads these stored cells anyway,
/// because `gradient_cost` recurses from a frame edge cell to the
/// copy's cell. The work is dead against the reference's copy and kept
/// so every buffer cell stays finite without an order-dependent read.
fn build_costs(apron: &Apron<'_>, window: &LivewireWindow) -> Result<CellCosts, GeomError> {
    let cells = usize::try_from(u64::from(window.width) * u64::from(window.height))
        .map_err(|_| GeomError::Degenerate)?;
    let mut gradient = alloc::vec![0.0; cells];
    let mut laplace = alloc::vec![0_u8; cells];
    for local_y in 0_u32..window.height {
        for local_x in 0_u32..window.width {
            let frame_x = window.origin_x + local_x;
            let frame_y = window.origin_y + local_y;
            let index =
                usize::try_from(u64::from(local_y) * u64::from(window.width) + u64::from(local_x))
                    .map_err(|_| GeomError::Degenerate)?;
            let magnitude = gradient_magnitude(apron, frame_x, frame_y)?;
            let quotient = if window.gmax.total_cmp(&0.0).is_eq() {
                0.0
            } else {
                magnitude / window.gmax
            };
            let stored = 1.0 - quotient;
            if !stored.is_finite() {
                return Err(GeomError::Frame);
            }
            *gradient.get_mut(index).ok_or(GeomError::Degenerate)? = stored;
            *laplace.get_mut(index).ok_or(GeomError::Degenerate)? =
                laplace_flag(apron, frame_x, frame_y)?;
        }
    }
    Ok(CellCosts { gradient, laplace })
}

/// The per-cell reference cost buffers the pre-pass builds.
struct CellCosts {
    /// `1 - g/gmax` per search cell, the value `gradMagnitude` stores.
    gradient: Vec<f64>,
    /// The Laplace kernel threshold flag per search cell.
    laplace: Vec<u8>,
}

/// Relax one 8-connected neighbour of `current` through the reference
/// step cost. A candidate replaces the stored cost only when it is
/// strictly smaller, and the heap then holds the cell once, decreased in
/// place where the reference removes the old entry before pushing, 106
/// to 111.
// The eight arguments are the plan's D3 buffers, each one memory the
// cap accounting names: the apron grey, the two cost buffers, the
// distance and parent fields, the settled flags and the heap.
#[allow(
    clippy::too_many_arguments,
    reason = "the plan's D3 buffers are one argument each"
)]
fn relax_neighbour(
    apron: &Apron<'_>,
    costs: &CellCosts,
    window: &LivewireWindow,
    distance: &mut [f64],
    parent: &mut [Option<usize>],
    settled: &[bool],
    heap: &mut IndexedHeap,
    current: usize,
    neighbour: usize,
) -> Result<(), GeomError> {
    if settled.get(neighbour).copied() == Some(true) {
        return Ok(());
    }
    let Some(current_dist) = distance.get(current).copied() else {
        return Err(GeomError::Degenerate);
    };
    let width_us = usize::try_from(u64::from(window.width)).map_err(|_| GeomError::Degenerate)?;
    let from_x = u32::try_from(current % width_us).map_err(|_| GeomError::Degenerate)?;
    let from_y = u32::try_from(current / width_us).map_err(|_| GeomError::Degenerate)?;
    let to_x = u32::try_from(neighbour % width_us).map_err(|_| GeomError::Degenerate)?;
    let to_y = u32::try_from(neighbour / width_us).map_err(|_| GeomError::Degenerate)?;
    let step = step_cost(
        apron,
        costs,
        window,
        window.origin_x + from_x,
        window.origin_y + from_y,
        window.origin_x + to_x,
        window.origin_y + to_y,
    )?;
    let candidate = current_dist + step;
    if !candidate.is_finite() {
        return Err(GeomError::Frame);
    }
    let Some(known) = distance.get(neighbour).copied() else {
        return Err(GeomError::Degenerate);
    };
    if candidate >= known {
        return Ok(());
    }
    if let Some(slot) = distance.get_mut(neighbour) {
        *slot = candidate;
    } else {
        return Err(GeomError::Degenerate);
    }
    if let Some(slot) = parent.get_mut(neighbour) {
        *slot = Some(current);
    } else {
        return Err(GeomError::Degenerate);
    }
    if heap.contains(neighbour)? {
        heap.decrease(neighbour, candidate)
    } else {
        heap.push(neighbour, candidate)
    }
}

/// Settle the reference cost field from one start anchor over the whole
/// padded window.
///
/// `grey` is the apron-inclusive window buffer, `(width + 4) *
/// (height + 4)` values row-major with stride `width + 4`, where
/// `grey[(y + 2) * stride + (x + 2)]` is the VOI-normalised grey of
/// frame pixel `(origin_x + x, origin_y + y)`. The two-pixel apron
/// carries real frame grey, S2, and the slots outside the frame are
/// never read because the frame-edge rules keep every kernel and
/// difference read inside the frame. `start` is a window cell. The
/// search is Dijkstra, 8 connected, strict improvement, with the lower
/// cell index winning an equal cost, and it settles every reachable
/// cell so a click snaps against the whole field.
///
/// # Errors
///
/// [`GeomError::Degenerate`] when a dimension is 0, the grey buffer
/// length does not match the window, the frame is smaller than 2 by 2,
/// the window leaves the frame, the start cell is out of range, or the
/// window is past [`LIVEWIRE_BYTE_CAP`]. [`GeomError::Frame`] when a
/// grey value or a cost is non-finite.
pub fn livewire_costs<S>(
    grey: &[f64],
    window: &LivewireWindow,
    start: Pt<S>,
) -> Result<LivewireField, GeomError> {
    let width_u = u64::from(window.width);
    let height_u = u64::from(window.height);
    if width_u == 0 || height_u == 0 {
        return Err(GeomError::Degenerate);
    }
    if window.frame_width < 2 || window.frame_height < 2 {
        return Err(GeomError::Degenerate);
    }
    if !window.gmax.is_finite() || window.gmax < 0.0 {
        return Err(GeomError::Frame);
    }
    let Some(total) = cap_bytes(width_u, height_u) else {
        return Err(GeomError::Degenerate);
    };
    if total > LIVEWIRE_BYTE_CAP {
        return Err(GeomError::Degenerate);
    }
    let stride = window.width.checked_add(4).ok_or(GeomError::Degenerate)?;
    let padded_height = window.height.checked_add(4).ok_or(GeomError::Degenerate)?;
    let expected = usize::try_from(u64::from(stride) * u64::from(padded_height))
        .map_err(|_| GeomError::Degenerate)?;
    if grey.len() != expected {
        return Err(GeomError::Degenerate);
    }
    for &value in grey {
        if !value.is_finite() {
            return Err(GeomError::Frame);
        }
    }
    // The window must sit inside the frame, so every search cell is a
    // real frame pixel.
    if window
        .origin_x
        .checked_add(window.width)
        .is_none_or(|edge| edge > window.frame_width)
        || window
            .origin_y
            .checked_add(window.height)
            .is_none_or(|edge| edge > window.frame_height)
    {
        return Err(GeomError::Degenerate);
    }
    let apron = Apron {
        grey,
        stride,
        origin_x: window.origin_x,
        origin_y: window.origin_y,
        frame_width: window.frame_width,
        frame_height: window.frame_height,
    };
    let costs = build_costs(&apron, window)?;
    let cells = usize::try_from(width_u * height_u).map_err(|_| GeomError::Degenerate)?;
    let mut distance = alloc::vec![f64::INFINITY; cells];
    let mut parent: Vec<Option<usize>> = alloc::vec![None; cells];
    let mut settled = alloc::vec![false; cells];
    let mut heap = IndexedHeap::new(cells)?;
    let start_x = integer_index(start.x, window.width)?;
    let start_y = integer_index(start.y, window.height)?;
    let start_index = flat_index(start_x, start_y, window.width)?;
    if let Some(slot) = distance.get_mut(start_index) {
        *slot = 0.0;
    } else {
        return Err(GeomError::Degenerate);
    }
    heap.push(start_index, 0.0)?;
    // Each cell settles once, so the guard is the cell count.
    let mut guard = cells;
    while let Some(entry) = heap.pop()? {
        if guard == 0 {
            return Err(GeomError::Degenerate);
        }
        guard -= 1;
        let current = usize::try_from(entry.1).map_err(|_| GeomError::Degenerate)?;
        let Some(already) = settled.get(current).copied() else {
            return Err(GeomError::Degenerate);
        };
        if already {
            continue;
        }
        if let Some(flag) = settled.get_mut(current) {
            *flag = true;
        } else {
            return Err(GeomError::Degenerate);
        }
        let width_us = usize::try_from(width_u).map_err(|_| GeomError::Degenerate)?;
        let x = current % width_us;
        let y = current / width_us;
        for step_y in -1_i64..=1 {
            for step_x in -1_i64..=1 {
                if step_x == 0 && step_y == 0 {
                    continue;
                }
                let next_x = i64::try_from(x)
                    .map_err(|_| GeomError::Frame)?
                    .checked_add(step_x)
                    .ok_or(GeomError::Degenerate)?;
                let next_y = i64::try_from(y)
                    .map_err(|_| GeomError::Frame)?
                    .checked_add(step_y)
                    .ok_or(GeomError::Degenerate)?;
                if next_x < 0 || next_y < 0 {
                    continue;
                }
                let next_x = u32::try_from(next_x).map_err(|_| GeomError::Degenerate)?;
                let next_y = u32::try_from(next_y).map_err(|_| GeomError::Degenerate)?;
                if next_x >= window.width || next_y >= window.height {
                    continue;
                }
                let neighbour = flat_index(next_x, next_y, window.width)?;
                relax_neighbour(
                    &apron,
                    &costs,
                    window,
                    &mut distance,
                    &mut parent,
                    &settled,
                    &mut heap,
                    current,
                    neighbour,
                )?;
            }
        }
    }
    Ok(LivewireField {
        width: window.width,
        height: window.height,
        start_index,
        distance,
        parent,
    })
}

/// One 8-connected reference-cost path from `start` to `goal`, the
/// convenience composition of [`livewire_costs`] and
/// [`LivewireField::path_to`].
///
/// # Errors
///
/// The refusals of [`livewire_costs`] and [`LivewireField::path_to`].
pub fn livewire_search<S>(
    grey: &[f64],
    window: &LivewireWindow,
    start: Pt<S>,
    goal: Pt<S>,
) -> Result<Vec<Pt<S>>, GeomError> {
    livewire_costs(grey, window, start)?.path_to(goal)
}
