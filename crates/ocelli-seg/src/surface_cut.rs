//! Surface mesh intersections in the held plane's physical basis.

use alloc::vec::Vec;
use core::mem::size_of;

use ocelli_core::Pt;

use crate::{ContourPlane, brush::same_number};

/// A finite line segment in the actual held plane, in millimetres.
pub type SurfaceCutSegment = [Pt<ContourPlane>; 2];

/// Why the surface could not be cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceCutError {
    Frame,
    Index,
    Budget,
    Allocation,
}

#[derive(Clone, Copy)]
struct IndexedEdge {
    nodes: [u32; 2],
    coplanar: bool,
}

enum TriangleCut {
    None,
    Crosses(SurfaceCutSegment),
    Edge([u32; 2]),
    Coplanar,
}

/// Cut indexed triangles by the held patient plane at local signed distance zero.
///
/// The vertices already carry physical coordinates in the held plane's
/// basis. The caller supplies its established coincidence allowance in
/// millimetres. A tangency at one point contributes no stroke. Each
/// indexed on-plane edge appears once, and edges shared by coplanar
/// faces are omitted.
///
/// # Errors
///
/// Refuses an invalid index, frame, or insufficient workspace.
pub fn cut_surface_plane(
    vertices: &[Pt<ContourPlane>],
    triangles: &[[u32; 3]],
    coincidence_mm: f64,
    available: usize,
) -> Result<Vec<SurfaceCutSegment>, SurfaceCutError> {
    if !coincidence_mm.is_finite() || coincidence_mm < 0.0 {
        return Err(SurfaceCutError::Frame);
    }
    let mut lines = 0_usize;
    let mut edges = 0_usize;
    for &triangle in triangles {
        match triangle_cut(vertices, triangle, coincidence_mm)? {
            TriangleCut::Crosses(_) => {
                lines = lines.checked_add(1).ok_or(SurfaceCutError::Budget)?;
            }
            TriangleCut::Edge(_) => {
                edges = edges.checked_add(1).ok_or(SurfaceCutError::Budget)?;
            }
            TriangleCut::Coplanar => {
                edges = edges.checked_add(3).ok_or(SurfaceCutError::Budget)?;
            }
            TriangleCut::None => {}
        }
    }
    let mut work = available;
    let mut in_plane = reserve::<IndexedEdge>(edges, &mut work)?;
    let mut result = reserve::<SurfaceCutSegment>(
        lines.checked_add(edges).ok_or(SurfaceCutError::Budget)?,
        &mut work,
    )?;
    for &[a, b, c] in triangles {
        match triangle_cut(vertices, [a, b, c], coincidence_mm)? {
            TriangleCut::Crosses(segment) => result.push(segment),
            TriangleCut::Edge(nodes) => in_plane.push(edge(nodes, false)),
            TriangleCut::Coplanar => {
                for nodes in [[a, b], [b, c], [c, a]] {
                    in_plane.push(edge(nodes, true));
                }
            }
            TriangleCut::None => {}
        }
    }
    in_plane.sort_unstable_by_key(|edge| edge.nodes);
    let mut pending = in_plane.as_slice();
    while let Some(first) = pending.first() {
        let end = pending.partition_point(|other| other.nodes == first.nodes);
        let (group, rest) = pending.split_at(end);
        pending = rest;
        if group.iter().filter(|item| item.coplanar).take(2).count() > 1 {
            continue;
        }
        let [a, b] = first.nodes;
        let a = flat(point(vertices, a)?);
        let b = flat(point(vertices, b)?);
        if different(a, b) {
            result.push([a, b]);
        }
    }
    Ok(result)
}

fn triangle_cut(
    vertices: &[Pt<ContourPlane>],
    triangle: [u32; 3],
    coincidence_mm: f64,
) -> Result<TriangleCut, SurfaceCutError> {
    let [a, b, c] = triangle.map(|index| point(vertices, index));
    let points = [a?, b?, c?];
    for point in &points {
        if !point.x.is_finite() || !point.y.is_finite() || !point.z.is_finite() {
            return Err(SurfaceCutError::Frame);
        }
    }
    let on = points.map(|point| point.z.abs() <= coincidence_mm);
    let [a, b, c] = triangle;
    if a == b || b == c || c == a {
        return Ok(TriangleCut::None);
    }
    match on {
        [true, true, true] => return Ok(TriangleCut::Coplanar),
        [true, true, false] => return Ok(TriangleCut::Edge([a, b])),
        [true, false, true] => return Ok(TriangleCut::Edge([a, c])),
        [false, true, true] => return Ok(TriangleCut::Edge([b, c])),
        _ => {}
    }
    let [a, b, c] = points;
    let [a_on, b_on, c_on] = on;
    let mut hits = [None, None];
    for ((start, start_on), (end, end_on)) in [
        ((a, a_on), (b, b_on)),
        ((b, b_on), (c, c_on)),
        ((c, c_on), (a, a_on)),
    ] {
        let crossing = if start_on {
            Some(flat(start))
        } else if !end_on && (start.z < 0.0) != (end.z < 0.0) {
            Some(intersect(start, end)?)
        } else {
            None
        };
        if let Some(hit) = crossing {
            let slot = hits
                .iter_mut()
                .find(|slot| slot.is_none())
                .ok_or(SurfaceCutError::Frame)?;
            *slot = Some(hit);
        }
    }
    match hits {
        [Some(a), Some(b)] if different(a, b) => Ok(TriangleCut::Crosses([a, b])),
        _ => Ok(TriangleCut::None),
    }
}

fn intersect(
    start: Pt<ContourPlane>,
    end: Pt<ContourPlane>,
) -> Result<Pt<ContourPlane>, SurfaceCutError> {
    let divisor = start.z - end.z;
    if !divisor.is_finite() {
        return Err(SurfaceCutError::Frame);
    }
    let t = start.z / divisor;
    let x = start.x + t * (end.x - start.x);
    let y = start.y + t * (end.y - start.y);
    if !t.is_finite() || !x.is_finite() || !y.is_finite() {
        return Err(SurfaceCutError::Frame);
    }
    Ok(Pt::new(x, y, 0.0))
}

fn point(vertices: &[Pt<ContourPlane>], index: u32) -> Result<Pt<ContourPlane>, SurfaceCutError> {
    usize::try_from(index)
        .ok()
        .and_then(|index| vertices.get(index))
        .copied()
        .ok_or(SurfaceCutError::Index)
}

fn flat(point: Pt<ContourPlane>) -> Pt<ContourPlane> {
    Pt::new(point.x, point.y, 0.0)
}

fn different(a: Pt<ContourPlane>, b: Pt<ContourPlane>) -> bool {
    !same_number(a.x, b.x) || !same_number(a.y, b.y)
}

fn edge([a, b]: [u32; 2], coplanar: bool) -> IndexedEdge {
    IndexedEdge {
        nodes: [a.min(b), a.max(b)],
        coplanar,
    }
}

fn debit<T>(count: usize, available: &mut usize) -> Result<(), SurfaceCutError> {
    let bytes = count
        .checked_mul(size_of::<T>())
        .ok_or(SurfaceCutError::Budget)?;
    *available = available
        .checked_sub(bytes)
        .ok_or(SurfaceCutError::Budget)?;
    Ok(())
}

fn reserve<T>(count: usize, available: &mut usize) -> Result<Vec<T>, SurfaceCutError> {
    debit::<T>(count, available)?;
    let mut out = Vec::new();
    out.try_reserve_exact(count)
        .map_err(|_| SurfaceCutError::Allocation)?;
    debit::<T>(out.capacity() - count, available)?;
    Ok(out)
}
