//! Contour stroke.
//!
//! DICOM PS3.3 C.8.8.6 names the geometric types. The points are patient
//! millimetres. F-064 projects them onto the world XY plane and strokes the
//! polyline. It does not fill and it does not force outline alpha.

use alloc::vec::Vec;

use ocelli_core::{Pt, World};

use crate::brush::same_number;
use crate::contour_edit::{IndexPoint, inside_polygon, on_segment};
use crate::labelmap::{LabelColourLut, Rgba8};
use crate::surface_cut::SurfaceCutSegment;

/// DICOM PS3.3 C.8.8.6 Contour Geometric Type, as a value rather than a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContourGeometricType {
    /// One point.
    Point,
    /// An open polyline on the draw plane.
    OpenPlanar,
    /// An open polyline. This presenter still requires the draw plane.
    OpenNonplanar,
    /// A closed polyline. The last point connects to the first.
    ClosedPlanar,
}

/// Coordinates relative to a held patient plane. X and y are tangential
/// millimetres, and z is signed distance from the plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContourPlane {}

/// The world XY plane a contour is drawn on.
pub type PlaneFrame = ContourFrame<World>;

/// The held patient plane's frame in its own millimetre basis.
pub type LocalContourFrame = ContourFrame<ContourPlane>;

/// A contour frame with its coordinate space carried by its origin.
///
/// Column `c` is half-away rounding of `(x - origin.x) / spacing_x_mm`.
/// Row `r` is the same formula on `y`. 0.5 becomes 1 and -0.5 becomes -1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContourFrame<S> {
    /// Millimetres of pixel `(0, 0)`.
    pub origin: Pt<S>,
    /// Millimetres per column. Must be finite and greater than zero.
    pub spacing_x_mm: f64,
    /// Millimetres per row. Must be finite and greater than zero.
    pub spacing_y_mm: f64,
}

/// A contour in patient coordinates.
pub type Contour = ContourPath<World>;

/// A contour in the selected plane's tangential and normal coordinates.
pub type LocalContour = ContourPath<ContourPlane>;

/// One contour. Segment 0 is background and has no colour.
#[derive(Debug, Clone, PartialEq)]
pub struct ContourPath<S> {
    /// Segment number. Numbers start at 1.
    pub segment: u16,
    /// How the points connect.
    pub kind: ContourGeometricType,
    /// Millimetres in the contour's coordinate space, in order.
    pub points: Vec<Pt<S>>,
}

/// Why a contour was not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContourError {
    /// Width or height is 0, or the stroke painted nothing inside the grid.
    Empty,
    /// The point list does not match the geometric type. A closed cut with
    /// more than two interpolated crossings, a joined span that leaves the
    /// ring, or a ring in the cut plane that joins across a vertex, uses
    /// this same refusal.
    Length,
    /// The segment has no colour. Nothing was written.
    MissingColour,
    /// A point is not on the frame's Z plane.
    OutOfPlane,
    /// The frame or a projected coordinate cannot be drawn.
    Frame,
    /// The destination is not four bytes per pixel.
    OutputLength,
    /// The requested contour cut exceeds its workspace allowance.
    Budget,
}

/// Write the contour stroke into `out`.
///
/// A refusal leaves `out` unchanged. Pixels outside the grid are skipped.
/// The stroke uses the LUT alpha.
///
/// # Errors
///
/// [`ContourError`] when the contour, the frame or the destination cannot
/// be drawn.
pub fn present_contour<S>(
    contour: &ContourPath<S>,
    frame: &ContourFrame<S>,
    lut: &LabelColourLut,
    width: u32,
    height: u32,
    out: &mut [u8],
) -> Result<(), ContourError> {
    check_frame(frame)?;
    if width == 0 || height == 0 {
        return Err(ContourError::Empty);
    }
    if !kind_len(contour.kind, contour.points.len()) {
        return Err(ContourError::Length);
    }
    let width_us = usize::try_from(width).map_err(|_| ContourError::Empty)?;
    let height_us = usize::try_from(height).map_err(|_| ContourError::Empty)?;
    let pixels = width_us.checked_mul(height_us).ok_or(ContourError::Empty)?;
    let bytes = pixels.checked_mul(4).ok_or(ContourError::Empty)?;
    if out.len() != bytes {
        return Err(ContourError::OutputLength);
    }
    let colour = lut
        .colour_bytes(contour.segment)
        .ok_or(ContourError::MissingColour)?;
    let mut projected = Vec::new();
    for point in &contour.points {
        projected.push(project(frame, *point)?);
    }
    let width_i = i32::try_from(width).map_err(|_| ContourError::Frame)?;
    let height_i = i32::try_from(height).map_err(|_| ContourError::Frame)?;
    let mut pending = alloc::vec![0_u8; bytes];
    let painted = {
        let mut raster = Raster {
            pending: &mut pending,
            width: width_i,
            height: height_i,
            colour,
        };
        let mut painted = false;
        paint_projected(&mut raster, contour.kind, &projected, &mut painted)?;
        painted
    };
    if !painted {
        return Err(ContourError::Empty);
    }
    out.copy_from_slice(&pending);
    Ok(())
}

/// Write one surface's cut strokes in its held plane. Shared and
/// overlapping pixels receive the colour once. An empty cut clears out.
///
/// # Errors
///
/// An invalid destination or endpoint is refused before writing.
pub fn stroke_surface_cut(
    segments: &[SurfaceCutSegment],
    frame: &LocalContourFrame,
    colour: Rgba8,
    extent: [u32; 2],
    out: &mut [u8],
) -> Result<(), ContourError> {
    check_frame(frame)?;
    let [width, height] = extent;
    if width == 0 || height == 0 {
        return Err(ContourError::Empty);
    }
    let bytes = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .and_then(|bytes| usize::try_from(bytes).ok())
        .ok_or(ContourError::OutputLength)?;
    if out.len() != bytes {
        return Err(ContourError::OutputLength);
    }
    let width = i32::try_from(width).map_err(|_| ContourError::Frame)?;
    let height = i32::try_from(height).map_err(|_| ContourError::Frame)?;
    for [start, end] in segments {
        project(frame, *start)?;
        project(frame, *end)?;
    }
    let Rgba8 { r, g, b, a } = colour;
    out.fill(0);
    let mut raster = Raster {
        pending: out,
        width,
        height,
        colour: [r, g, b, a],
    };
    for [start, end] in segments {
        let (x0, y0) = project(frame, *start)?;
        let (x1, y1) = project(frame, *end)?;
        stroke(&mut raster, x0, y0, x1, y1)?;
    }
    Ok(())
}

/// Keep a coincident RT path or cut a transverse closed ring at zero
/// signed distance. An open path is drawn only when coincident. The
/// caller owns the projected input allocation and passes its remaining
/// workspace after that allocation.
///
/// # Errors
///
/// Returns a named refusal for a nondrawable path or workspace exhaustion.
pub fn cut_rt_contour(
    local: LocalContour,
    available: usize,
) -> Result<Option<LocalContour>, ContourError> {
    let count = local.points.len();
    if !kind_len(local.kind, count)
        || local
            .points
            .iter()
            .any(|point| !point.x.is_finite() || !point.y.is_finite() || !point.z.is_finite())
        || local.kind == ContourGeometricType::OpenNonplanar
    {
        return Err(ContourError::Frame);
    }
    let stroke_bytes = size_of::<(i32, i32)>();
    if local
        .points
        .iter()
        .all(|point| point.z.to_bits() == 0.0_f64.to_bits())
    {
        let bytes = count
            .checked_mul(stroke_bytes)
            .ok_or(ContourError::Budget)?;
        if bytes > available {
            return Err(ContourError::Budget);
        }
        return Ok(Some(local));
    }
    if local.points.iter().all(|point| point.z > 0.0)
        || local.points.iter().all(|point| point.z < 0.0)
    {
        return Ok(None);
    }
    if local.kind != ContourGeometricType::ClosedPlanar {
        return Err(ContourError::OutOfPlane);
    }
    // Each source edge can emit at most two coordinates. The closed cut
    // also orders emitted points and tests their intervening spans.
    let emitted = count.checked_mul(2).ok_or(ContourError::Budget)?;
    let points = emitted
        .checked_mul(size_of::<(Pt<ContourPlane>, f64, usize)>() + stroke_bytes)
        .ok_or(ContourError::Budget)?;
    let ring = count
        .checked_mul(size_of::<(Pt<ContourPlane>, IndexPoint)>())
        .ok_or(ContourError::Budget)?;
    if points.checked_add(ring).ok_or(ContourError::Budget)? > available {
        return Err(ContourError::Budget);
    }
    match intersect_contour(&local, 0.0) {
        Ok(cut) => Ok(Some(cut)),
        Err(ContourError::Empty) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Cut `contour` where its coordinate space has `z = plane_z`.
///
/// A point is on the plane when its Z bits match `plane_z`, so `-0.0` and
/// `+0.0` stay different. A zero of the other sign adds no point. A crossing
/// uses `t = (plane_z - z0) / (z1 - z0)`.
/// A finite `t` is used, including one that rounds to 0 or 1, and the stored
/// Z is `plane_z`. A non-finite denominator or a non-finite `t` is refused.
/// A closed contour with more than two interpolated crossings is refused.
/// A closed cut is also refused when a joined span leaves the ring. A
/// negative-zero vertex on that span does not hide the gap. A ring that
/// lies in the cut plane does not join across that vertex. A span
/// that is a source edge on the plane stays. One contour cannot hold two
/// pieces. The points of a closed cut are ordered along the chord. The
/// whole contour is returned unchanged when every point is already on
/// the plane.
///
/// # Errors
///
/// [`ContourError::Frame`] for a non-finite plane, coordinate, denominator, `t`,
/// midpoint or ring normal.
/// [`ContourError::Length`] when the geometric type does not match the
/// point count, when a closed contour has more than two interpolated
/// crossings, when a joined span leaves the ring, or when a ring in the
/// cut plane joins a pair that is not a source edge.
/// [`ContourError::Empty`] when the plane misses the contour.
pub fn intersect_contour<S>(
    contour: &ContourPath<S>,
    plane_z: f64,
) -> Result<ContourPath<S>, ContourError> {
    if !plane_z.is_finite() {
        return Err(ContourError::Frame);
    }
    if !kind_len(contour.kind, contour.points.len()) {
        return Err(ContourError::Length);
    }
    for point in &contour.points {
        if !point.x.is_finite() || !point.y.is_finite() || !point.z.is_finite() {
            return Err(ContourError::Frame);
        }
    }
    let mut entirely_on_plane = true;
    for point in &contour.points {
        if point.z.to_bits() != plane_z.to_bits() {
            entirely_on_plane = false;
            break;
        }
    }
    if entirely_on_plane {
        return Ok(ContourPath {
            segment: contour.segment,
            kind: contour.kind,
            points: contour.points.clone(),
        });
    }
    if contour.kind == ContourGeometricType::Point {
        return Err(ContourError::Empty);
    }
    let mut emitted = Vec::new();
    let count = contour.points.len();
    let segments = if contour.kind == ContourGeometricType::ClosedPlanar {
        count
    } else {
        count - 1
    };
    let mut crossings = 0_usize;
    for index in 0..segments {
        let Some(start) = contour.points.get(index) else {
            return Err(ContourError::Length);
        };
        let next = if index + 1 == count { 0 } else { index + 1 };
        let Some(end) = contour.points.get(next) else {
            return Err(ContourError::Length);
        };
        if emit_segment(&mut emitted, *start, *end, plane_z)? {
            crossings += 1;
        }
    }
    if contour.kind == ContourGeometricType::ClosedPlanar {
        // One contour holds one piece. More than two interpolated crossings
        // joins separate arms across the gap outside the ring.
        if crossings > 2 {
            return Err(ContourError::Length);
        }
        close_ring(&mut emitted);
        order_along_chord(&mut emitted)?;
        refuse_gap_outside_ring(contour, plane_z, &emitted)?;
    }
    if emitted.is_empty() {
        return Err(ContourError::Empty);
    }
    let kind = if emitted.len() == 1 {
        ContourGeometricType::Point
    } else {
        ContourGeometricType::OpenPlanar
    };
    Ok(ContourPath {
        segment: contour.segment,
        kind,
        points: emitted,
    })
}

/// Emit the plane hit of one segment.
///
/// The boolean is true only for an interpolated crossing. A vertex that
/// already lies on the plane does not count.
fn emit_segment<S>(
    out: &mut Vec<Pt<S>>,
    start: Pt<S>,
    end: Pt<S>,
    plane_z: f64,
) -> Result<bool, ContourError> {
    let start_on = start.z.to_bits() == plane_z.to_bits();
    let end_on = end.z.to_bits() == plane_z.to_bits();
    if start_on && end_on {
        push_unique(out, start);
        push_unique(out, end);
        return Ok(false);
    }
    if start_on {
        push_unique(out, start);
        return Ok(false);
    }
    if end_on {
        push_unique(out, end);
        return Ok(false);
    }
    // A zero of the other sign is not on the plane and it is not a side.
    if same_number(start.z, plane_z) || same_number(end.z, plane_z) {
        return Ok(false);
    }
    let start_below = start.z < plane_z;
    let end_below = end.z < plane_z;
    if start_below == end_below {
        return Ok(false);
    }
    let dz = end.z - start.z;
    if !dz.is_finite() {
        return Err(ContourError::Frame);
    }
    let t = (plane_z - start.z) / dz;
    if !t.is_finite() {
        return Err(ContourError::Frame);
    }
    let x = start.x + t * (end.x - start.x);
    let y = start.y + t * (end.y - start.y);
    if !x.is_finite() || !y.is_finite() {
        return Err(ContourError::Frame);
    }
    push_unique(out, Pt::new(x, y, plane_z));
    Ok(true)
}

/// A closed ring emits its first vertex again from the last segment.
fn close_ring<S>(out: &mut Vec<Pt<S>>) {
    let Some(first) = out.first().copied() else {
        return;
    };
    let Some(last) = out.last().copied() else {
        return;
    };
    if out.len() > 1 && same_point(first, last) {
        out.pop();
    }
}

/// Order a closed cut along the chord.
///
/// The walk can start on a vertex in the middle. After the repeated end
/// is dropped, the first and last points name the direction.
fn order_along_chord<S>(points: &mut [Pt<S>]) -> Result<(), ContourError> {
    if points.len() < 2 {
        return Ok(());
    }
    let Some(first) = points.first().copied() else {
        return Ok(());
    };
    let Some(last) = points.last().copied() else {
        return Ok(());
    };
    let dx = last.x - first.x;
    let dy = last.y - first.y;
    let dz = last.z - first.z;
    if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() {
        return Err(ContourError::Frame);
    }
    if same_number(dx, 0.0) && same_number(dy, 0.0) && same_number(dz, 0.0) {
        return Ok(());
    }
    let mut keys = Vec::with_capacity(points.len());
    for point in points.iter() {
        let dot = point.x * dx + point.y * dy + point.z * dz;
        if !dot.is_finite() {
            return Err(ContourError::Frame);
        }
        let key = if same_number(dot, 0.0) { 0.0 } else { dot };
        keys.push(key);
    }
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|&left, &right| {
        let Some(left_key) = keys.get(left) else {
            return core::cmp::Ordering::Equal;
        };
        let Some(right_key) = keys.get(right) else {
            return core::cmp::Ordering::Equal;
        };
        left_key.total_cmp(right_key)
    });
    let mut sorted = Vec::with_capacity(points.len());
    for index in order {
        let Some(point) = points.get(index).copied() else {
            return Err(ContourError::Length);
        };
        sorted.push(point);
    }
    points.copy_from_slice(&sorted);
    Ok(())
}

fn same_point<S>(left: Pt<S>, right: Pt<S>) -> bool {
    left.x.to_bits() == right.x.to_bits()
        && left.y.to_bits() == right.y.to_bits()
        && left.z.to_bits() == right.z.to_bits()
}

/// Refuse a closed cut whose joined span is not inside the ring.
///
/// A source edge that already lies on the plane is the boundary, so that
/// span stays. Any other span is kept only when its midpoint is inside.
fn refuse_gap_outside_ring<S>(
    contour: &ContourPath<S>,
    plane_z: f64,
    emitted: &[Pt<S>],
) -> Result<(), ContourError> {
    if emitted.len() < 2 {
        return Ok(());
    }
    let axis = drop_axis(&contour.points)?;
    let mut polygon = Vec::with_capacity(contour.points.len());
    for point in &contour.points {
        let (x, y) = dropped_pair(*point, axis);
        if !x.is_finite() || !y.is_finite() {
            return Err(ContourError::Frame);
        }
        polygon.push(IndexPoint { x, y });
    }
    for pair in emitted.windows(2) {
        let Some(start) = pair.first().copied() else {
            return Err(ContourError::Length);
        };
        let Some(end) = pair.get(1).copied() else {
            return Err(ContourError::Length);
        };
        if same_point(start, end) || pair_is_on_plane_edge(contour, plane_z, start, end) {
            continue;
        }
        // The ring lies in the cut plane. A pair that is not a source edge
        // joins across a vertex the cut did not emit.
        if contour
            .points
            .iter()
            .all(|point| same_number(point.z, plane_z))
        {
            return Err(ContourError::Length);
        }
        let splits = span_splits(contour, plane_z, start, end)?;
        for piece in splits.windows(2) {
            let Some(piece_start) = piece.first().copied() else {
                return Err(ContourError::Length);
            };
            let Some(piece_end) = piece.get(1).copied() else {
                return Err(ContourError::Length);
            };
            if same_point(piece_start, piece_end) {
                continue;
            }
            let mid = midpoint(piece_start, piece_end)?;
            let (px, py) = dropped_pair(mid, axis);
            if !px.is_finite() || !py.is_finite() {
                return Err(ContourError::Frame);
            }
            let inside = inside_polygon(px, py, &polygon).map_err(|_| ContourError::Frame)?;
            if !inside {
                return Err(ContourError::Length);
            }
        }
    }
    Ok(())
}

/// Split a span at negative-zero vertices that lie on it.
///
/// Those vertices are not emitted. They still divide the span, so a gap
/// between them is tested on its own.
fn span_splits<S>(
    contour: &ContourPath<S>,
    plane_z: f64,
    start: Pt<S>,
    end: Pt<S>,
) -> Result<Vec<Pt<S>>, ContourError> {
    let mut splits = Vec::new();
    splits.push(start);
    for point in &contour.points {
        if point.z.to_bits() == plane_z.to_bits() || !same_number(point.z, plane_z) {
            continue;
        }
        if !strictly_between_xy(*point, start, end)? {
            continue;
        }
        splits.push(*point);
    }
    splits.push(end);
    order_along_chord(&mut splits)?;
    Ok(splits)
}

fn strictly_between_xy<S>(point: Pt<S>, start: Pt<S>, end: Pt<S>) -> Result<bool, ContourError> {
    if same_xy(point, start) || same_xy(point, end) {
        return Ok(false);
    }
    on_segment(
        point.x,
        point.y,
        IndexPoint {
            x: start.x,
            y: start.y,
        },
        IndexPoint { x: end.x, y: end.y },
    )
    .map_err(|_| ContourError::Frame)
}

fn same_xy<S>(left: Pt<S>, right: Pt<S>) -> bool {
    same_number(left.x, right.x) && same_number(left.y, right.y)
}

fn pair_is_on_plane_edge<S>(
    contour: &ContourPath<S>,
    plane_z: f64,
    start: Pt<S>,
    end: Pt<S>,
) -> bool {
    let count = contour.points.len();
    for index in 0..count {
        let Some(edge_start) = contour.points.get(index).copied() else {
            return false;
        };
        let next = if index + 1 == count { 0 } else { index + 1 };
        let Some(edge_end) = contour.points.get(next).copied() else {
            return false;
        };
        if edge_start.z.to_bits() != plane_z.to_bits() || edge_end.z.to_bits() != plane_z.to_bits()
        {
            continue;
        }
        let forward = same_point(edge_start, start) && same_point(edge_end, end);
        let reverse = same_point(edge_start, end) && same_point(edge_end, start);
        if forward || reverse {
            return true;
        }
    }
    false
}

fn midpoint<S>(start: Pt<S>, end: Pt<S>) -> Result<Pt<S>, ContourError> {
    let x = start.x * 0.5 + end.x * 0.5;
    let y = start.y * 0.5 + end.y * 0.5;
    let z = start.z * 0.5 + end.z * 0.5;
    if !x.is_finite() || !y.is_finite() || !z.is_finite() {
        return Err(ContourError::Frame);
    }
    Ok(Pt::new(x, y, z))
}

#[derive(Clone, Copy)]
enum DropAxis {
    X,
    Y,
    Z,
}

/// Drop the largest normal axis. A tie drops Z before Y.
fn drop_axis<S>(points: &[Pt<S>]) -> Result<DropAxis, ContourError> {
    let mut nx = 0.0_f64;
    let mut ny = 0.0_f64;
    let mut nz = 0.0_f64;
    let count = points.len();
    for index in 0..count {
        let Some(current) = points.get(index) else {
            return Err(ContourError::Length);
        };
        let next_index = if index + 1 == count { 0 } else { index + 1 };
        let Some(next) = points.get(next_index) else {
            return Err(ContourError::Length);
        };
        nx += (current.y - next.y) * (current.z + next.z);
        ny += (current.z - next.z) * (current.x + next.x);
        nz += (current.x - next.x) * (current.y + next.y);
    }
    if !nx.is_finite() || !ny.is_finite() || !nz.is_finite() {
        return Err(ContourError::Frame);
    }
    let ax = nx.abs();
    let ay = ny.abs();
    let az = nz.abs();
    if same_number(ax, 0.0) && same_number(ay, 0.0) && same_number(az, 0.0) {
        return Err(ContourError::Frame);
    }
    if az >= ax && az >= ay {
        Ok(DropAxis::Z)
    } else if ay >= ax {
        Ok(DropAxis::Y)
    } else {
        Ok(DropAxis::X)
    }
}

fn dropped_pair<S>(point: Pt<S>, axis: DropAxis) -> (f64, f64) {
    match axis {
        DropAxis::X => (point.y, point.z),
        DropAxis::Y => (point.x, point.z),
        DropAxis::Z => (point.x, point.y),
    }
}

fn push_unique<S>(out: &mut Vec<Pt<S>>, point: Pt<S>) {
    if let Some(last) = out.last()
        && same_point(*last, point)
    {
        return;
    }
    out.push(point);
}

fn paint_projected(
    raster: &mut Raster<'_>,
    kind: ContourGeometricType,
    projected: &[(i32, i32)],
    painted: &mut bool,
) -> Result<(), ContourError> {
    if kind == ContourGeometricType::Point {
        let Some(&(x, y)) = projected.first() else {
            return Err(ContourError::Length);
        };
        *painted = plot(raster, x, y)?;
    } else {
        for index in 1..projected.len() {
            let Some(&(x0, y0)) = projected.get(index - 1) else {
                return Err(ContourError::Length);
            };
            let Some(&(x1, y1)) = projected.get(index) else {
                return Err(ContourError::Length);
            };
            if stroke(raster, x0, y0, x1, y1)? {
                *painted = true;
            }
        }
        if kind == ContourGeometricType::ClosedPlanar {
            let Some(&(x0, y0)) = projected.last() else {
                return Err(ContourError::Length);
            };
            let Some(&(x1, y1)) = projected.first() else {
                return Err(ContourError::Length);
            };
            if stroke(raster, x0, y0, x1, y1)? {
                *painted = true;
            }
        }
    }
    Ok(())
}

fn kind_len(kind: ContourGeometricType, count: usize) -> bool {
    match kind {
        ContourGeometricType::Point => count == 1,
        ContourGeometricType::OpenPlanar | ContourGeometricType::OpenNonplanar => count >= 2,
        ContourGeometricType::ClosedPlanar => count >= 3,
    }
}

fn check_frame<S>(frame: &ContourFrame<S>) -> Result<(), ContourError> {
    if !frame.origin.x.is_finite() || !frame.origin.y.is_finite() || !frame.origin.z.is_finite() {
        return Err(ContourError::Frame);
    }
    if !frame.spacing_x_mm.is_finite() || !frame.spacing_y_mm.is_finite() {
        return Err(ContourError::Frame);
    }
    if frame.spacing_x_mm <= 0.0 || frame.spacing_y_mm <= 0.0 {
        return Err(ContourError::Frame);
    }
    Ok(())
}

fn project<S>(frame: &ContourFrame<S>, point: Pt<S>) -> Result<(i32, i32), ContourError> {
    if !point.x.is_finite() || !point.y.is_finite() || !point.z.is_finite() {
        return Err(ContourError::Frame);
    }
    if point.z.to_bits() != frame.origin.z.to_bits() {
        return Err(ContourError::OutOfPlane);
    }
    let column = round_half_away((point.x - frame.origin.x) / frame.spacing_x_mm);
    let row = round_half_away((point.y - frame.origin.y) / frame.spacing_y_mm);
    Ok((rounded_i32(column)?, rounded_i32(row)?))
}

/// `f64::round` is not available in this `no_std` crate. Half steps go away
/// from zero, which is that function's rule. The added magnitude is just
/// under one half. Adding a full half turns the float below `0.5` into `1`.
fn round_half_away(value: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    const DELTA: f64 = 0.5 - 0.25 * f64::EPSILON;
    let shifted = if value.is_sign_negative() {
        value - DELTA
    } else {
        value + DELTA
    };
    trunc_toward_zero(shifted)
}

fn trunc_toward_zero(value: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let bits = value.to_bits();
    let biased = (bits >> 52) & 0x7ff;
    let Ok(biased) = u32::try_from(biased) else {
        return value;
    };
    if biased < 1023 {
        return 0.0;
    }
    let unbiased = biased - 1023;
    if unbiased >= 52 {
        return value;
    }
    let drop = 52 - unbiased;
    let cleared = bits & !((1_u64 << drop) - 1);
    f64::from_bits(cleared)
}

fn rounded_i32(rounded: f64) -> Result<i32, ContourError> {
    if !rounded.is_finite() {
        return Err(ContourError::Frame);
    }
    if rounded > -1.0 && rounded < 1.0 {
        return Ok(0);
    }
    let negative = rounded < 0.0;
    let magnitude = if negative { -rounded } else { rounded };
    let whole = magnitude_u32(magnitude).ok_or(ContourError::Frame)?;
    if negative {
        if whole == 1_u32 << 31 {
            return Ok(i32::MIN);
        }
        let positive = i32::try_from(whole).map_err(|_| ContourError::Frame)?;
        return positive.checked_neg().ok_or(ContourError::Frame);
    }
    i32::try_from(whole).map_err(|_| ContourError::Frame)
}

/// Build one contour from patient-space RTSTRUCT points.
///
/// PS3.3 C.8.8.6 names the geometric type. The points stay in patient
/// millimetres. A z value is on the slice when its absolute distance from
/// `slice_z` is at most half of `spacing`. The stored z is the caller z.
/// Segment 0 is refused. This function does not project and it does not
/// call [`present_contour`].
///
/// # Errors
///
/// [`ContourError::MissingColour`] for segment 0.
/// [`ContourError::Length`] when the existing geometric-type length rule refuses the point count.
/// [`ContourError::OutOfPlane`] for a spacing that is not finite and
/// greater than 0, or for a z outside the slab.
/// [`ContourError::Frame`] for a non-finite point.
pub fn import_rtstruct_contour(
    segment: u16,
    kind: ContourGeometricType,
    points: &[Pt<World>],
    slice_z: f64,
    spacing: f64,
) -> Result<Contour, ContourError> {
    if segment == 0 {
        return Err(ContourError::MissingColour);
    }
    if !kind_len(kind, points.len()) {
        return Err(ContourError::Length);
    }
    if !spacing.is_finite() || spacing <= 0.0 || !slice_z.is_finite() {
        return Err(ContourError::OutOfPlane);
    }
    let half = spacing / 2.0;
    let mut stored = Vec::with_capacity(points.len());
    for point in points {
        if !point.x.is_finite() || !point.y.is_finite() || !point.z.is_finite() {
            return Err(ContourError::Frame);
        }
        let distance = (point.z - slice_z).abs();
        if distance > half {
            return Err(ContourError::OutOfPlane);
        }
        stored.push(Pt::new(point.x, point.y, point.z));
    }
    Ok(Contour {
        segment,
        kind,
        points: stored,
    })
}

fn magnitude_u32(value: f64) -> Option<u32> {
    if value > f64::from(u32::MAX) {
        return None;
    }
    let bits = value.to_bits();
    let biased = u32::try_from((bits >> 52) & 0x7ff).ok()?;
    if biased < 1023 {
        return Some(0);
    }
    let unbiased = biased - 1023;
    if unbiased >= 32 {
        return None;
    }
    let mantissa = (bits & ((1_u64 << 52) - 1)) | (1_u64 << 52);
    let shift = 52 - unbiased;
    u32::try_from(mantissa >> shift).ok()
}

struct Raster<'a> {
    pending: &'a mut [u8],
    width: i32,
    height: i32,
    colour: [u8; 4],
}

fn stroke(
    raster: &mut Raster<'_>,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) -> Result<bool, ContourError> {
    let dx = i64::from(x1) - i64::from(x0);
    let dy = i64::from(y1) - i64::from(y0);
    let x_major = dx.abs() >= dy.abs();
    let (major, minor, run, rise, extent) = if x_major {
        (x0, y0, dx, dy, raster.width)
    } else {
        (y0, x0, dy, dx, raster.height)
    };
    if run == 0 {
        return plot(raster, x0, y0);
    }
    let major = i64::from(major);
    let minor = i64::from(minor);
    let step = run.signum();
    let rise_step = rise.signum();
    let length = run.abs();
    let last_visible = i64::from(extent) - 1;
    let (near, far) = if step > 0 {
        (-major, last_visible - major)
    } else {
        (major - last_visible, major)
    };
    let first = near.max(0);
    let last = far.min(length);
    if first > last {
        return Ok(false);
    }

    // Start at the original directed Bresenham phase. Rounding a clipped
    // endpoint would change the half-step tie and the visible stroke.
    let period = 2 * length;
    let delta = 2 * rise.abs();
    let initial = i128::from(first) * i128::from(delta) + i128::from(length - 1);
    let period_wide = i128::from(period);
    let offset = i64::try_from(initial / period_wide).map_err(|_| ContourError::Frame)?;
    let mut phase = i64::try_from(initial % period_wide).map_err(|_| ContourError::Frame)?;
    let mut along_minor = minor + rise_step * offset;
    let mut painted = false;
    for i in first..=last {
        let along_major = major + step * i;
        let (x, y) = if x_major {
            (along_major, along_minor)
        } else {
            (along_minor, along_major)
        };
        painted |= plot(
            raster,
            i32::try_from(x).map_err(|_| ContourError::Frame)?,
            i32::try_from(y).map_err(|_| ContourError::Frame)?,
        )?;
        phase += delta;
        if phase >= period {
            phase -= period;
            along_minor += rise_step;
        }
    }
    Ok(painted)
}

fn plot(raster: &mut Raster<'_>, x: i32, y: i32) -> Result<bool, ContourError> {
    if x < 0 || y < 0 || x >= raster.width || y >= raster.height {
        return Ok(false);
    }
    let x_u = u32::try_from(x).map_err(|_| ContourError::Frame)?;
    let y_u = u32::try_from(y).map_err(|_| ContourError::Frame)?;
    let width_u = u32::try_from(raster.width).map_err(|_| ContourError::Frame)?;
    let offset = y_u
        .checked_mul(width_u)
        .ok_or(ContourError::Frame)?
        .checked_add(x_u)
        .ok_or(ContourError::Frame)?;
    let start = offset.checked_mul(4).ok_or(ContourError::Frame)?;
    let start_us = usize::try_from(start).map_err(|_| ContourError::Frame)?;
    let end = start_us.checked_add(4).ok_or(ContourError::Frame)?;
    let Some(slot) = raster.pending.get_mut(start_us..end) else {
        return Err(ContourError::OutputLength);
    };
    slot.copy_from_slice(&raster.colour);
    Ok(true)
}
