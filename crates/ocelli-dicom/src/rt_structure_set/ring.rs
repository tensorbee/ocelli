//! Ordered endpoint sweep for a closed ring in its dominant patient projection.

use std::cmp::Ordering;

use super::{
    RtStructureSetError as Error, Space, check_adjacent_overlap, orientation::orientation,
};

pub(super) fn check_ring(
    points: &[[f64; 3]],
    normal: Result<[f64; 3], Error>,
    available: usize,
) -> Result<(), Error> {
    let [x, y, z] = normal
        .as_ref()
        .copied()
        .unwrap_or([0.0, 0.0, 1.0])
        .map(f64::abs);
    let project: fn([f64; 3]) -> [f64; 2] = if x >= y && x >= z {
        |[_, y, z]| [y, z]
    } else if y >= z {
        |[x, _, z]| [x, z]
    } else {
        |[x, y, _]| [x, y]
    };
    let mut scratch = Space(available);
    let mut events = scratch.vec(points.len())?;
    events.extend((0..points.len()).zip(points.iter().copied().map(project)));
    let compare = |a: &(usize, [f64; 2]), b: &(usize, [f64; 2])| {
        compare_point(a.1, b.1).then_with(|| {
            // Keep exactly equal source vertices together even when
            // distinct source vertices project to the same point.
            match (points.get(a.0), points.get(b.0)) {
                (Some(&[ax, ay, az]), Some(&[bx, by, bz])) => {
                    compare_point([ax, ay], [bx, by]).then_with(|| compare_coordinate(az, bz))
                }
                _ => Ordering::Equal,
            }
        })
    };
    events.sort_unstable_by(compare);
    if events
        .iter()
        .zip(events.iter().skip(1))
        .any(|(a, b)| compare(a, b).is_eq())
    {
        return Err(Error::RepeatedVertex);
    }
    check_adjacent_overlap(points)?;
    normal?;
    if events
        .iter()
        .zip(events.iter().skip(1))
        .any(|(a, b)| compare_point(a.1, b.1).is_eq())
    {
        return Err(Error::RepeatedVertex);
    }
    let mut nodes = scratch.vec(points.len())?;
    nodes.resize(points.len(), Node::default());
    let mut sweep = Sweep {
        points,
        project,
        nodes,
        root: None,
    };
    for (vertex, point) in events {
        let previous = if vertex == 0 {
            points.len() - 1
        } else {
            vertex - 1
        };
        let edges = [
            (previous, sweep.edge(previous)?),
            (vertex, sweep.edge(vertex)?),
        ];
        // Lexicographic events are equivalent to a positive infinitesimal
        // shear in the sweep direction. Vertical edges need no special case.
        for (id, edge) in edges {
            if compare_point(point, edge.end).is_eq() {
                sweep.remove(id)?;
            }
        }
        for (id, edge) in edges {
            if compare_point(point, edge.start).is_eq() {
                sweep.insert(id)?;
            }
        }
    }
    Ok(())
}

fn compare_coordinate(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or_else(|| a.total_cmp(&b))
}

fn compare_point([ax, ay]: [f64; 2], [bx, by]: [f64; 2]) -> Ordering {
    compare_coordinate(ax, bx).then_with(|| compare_coordinate(ay, by))
}

#[derive(Clone, Copy)]
struct Edge {
    start: [f64; 2],
    end: [f64; 2],
}

impl Edge {
    fn side(self, point: [f64; 2]) -> Ordering {
        orientation(self.start, self.end, point)
    }

    fn contains(self, point: [f64; 2]) -> bool {
        !compare_point(point, self.start).is_lt() && !compare_point(point, self.end).is_gt()
    }

    fn intersects(self, other: Self) -> bool {
        let a = self.side(other.start);
        let b = self.side(other.end);
        let c = other.side(self.start);
        let d = other.side(self.end);
        (a.is_eq() && self.contains(other.start))
            || (b.is_eq() && self.contains(other.end))
            || (c.is_eq() && other.contains(self.start))
            || (d.is_eq() && other.contains(self.end))
            || (a.is_lt() && b.is_gt() || a.is_gt() && b.is_lt())
                && (c.is_lt() && d.is_gt() || c.is_gt() && d.is_lt())
    }
}

type Link = Option<usize>;

#[derive(Clone, Copy, Default)]
struct Node {
    lower: Link,
    upper: Link,
    height: u8,
}

#[derive(Clone, Copy)]
enum Side {
    Lower,
    Upper,
}

impl Side {
    fn opposite(self) -> Self {
        match self {
            Self::Lower => Self::Upper,
            Self::Upper => Self::Lower,
        }
    }
}

impl Node {
    fn child(&self, side: Side) -> Link {
        match side {
            Side::Lower => self.lower,
            Side::Upper => self.upper,
        }
    }

    fn set_child(&mut self, side: Side, child: Link) {
        match side {
            Side::Lower => self.lower = child,
            Side::Upper => self.upper = child,
        }
    }
}

// An AVL tree keeps at most one charged node per source edge. Its depth and
// the amount of recursive stack are logarithmic even for ordered contours.
struct Sweep<'a> {
    points: &'a [[f64; 3]],
    project: fn([f64; 3]) -> [f64; 2],
    nodes: Vec<Node>,
    root: Link,
}

impl Sweep<'_> {
    fn edge(&self, id: usize) -> Result<Edge, Error> {
        let a = self.points.get(id).copied().ok_or(Error::RingTopology)?;
        let b = self
            .points
            .get(id + 1)
            .or_else(|| self.points.first())
            .copied()
            .ok_or(Error::RingTopology)?;
        let [a, b] = [(self.project)(a), (self.project)(b)];
        let (start, end) = if compare_point(a, b).is_lt() {
            (a, b)
        } else {
            (b, a)
        };
        Ok(Edge { start, end })
    }

    fn edge_order(&self, a: usize, b: usize) -> Result<Ordering, Error> {
        let left = self.edge(a)?;
        let right = self.edge(b)?;
        // Evaluate toward the right of the later start. Until two active
        // edges touch or cross, this vertical order cannot change. A
        // new neighboring pair is checked across its entire overlap.
        let order = if compare_point(left.start, right.start).is_lt() {
            left.side(right.start)
                .then_with(|| left.side(right.end))
                .reverse()
        } else {
            right.side(left.start).then_with(|| right.side(left.end))
        };
        Ok(order.then_with(|| a.cmp(&b)))
    }

    fn check_neighbors(&self, a: Link, b: Link) -> Result<(), Error> {
        let (Some(a), Some(b)) = (a, b) else {
            return Ok(());
        };
        let distance = a.abs_diff(b);
        if distance == 1 || distance == self.points.len() - 1 {
            let first = self.edge(a)?;
            let second = self.edge(b)?;
            if first.side(second.start).is_eq()
                && first.side(second.end).is_eq()
                && compare_point(first.start, second.end).is_lt()
                && compare_point(second.start, first.end).is_lt()
            {
                return Err(Error::AdjacentOverlap);
            }
            return Ok(());
        }
        if self.edge(a)?.intersects(self.edge(b)?) {
            return Err(Error::RingTopology);
        }
        Ok(())
    }

    fn insert(&mut self, id: usize) -> Result<(), Error> {
        let (lower, upper) = self.neighbors(id)?;
        self.check_neighbors(lower, Some(id))?;
        self.check_neighbors(Some(id), upper)?;
        self.root = Some(self.insert_at(self.root, id)?);
        Ok(())
    }

    fn remove(&mut self, id: usize) -> Result<(), Error> {
        let (lower, upper) = self.neighbors(id)?;
        self.check_neighbors(lower, upper)?;
        self.root = self.remove_at(self.root, id)?;
        Ok(())
    }

    fn neighbors(&self, id: usize) -> Result<(Link, Link), Error> {
        let mut lower = None;
        let mut upper = None;
        let mut cursor = self.root;
        while let Some(index) = cursor {
            let node = self.node(index)?;
            match self.edge_order(id, index)? {
                Ordering::Less => {
                    upper = cursor;
                    cursor = node.lower;
                }
                Ordering::Greater => {
                    lower = cursor;
                    cursor = node.upper;
                }
                Ordering::Equal => {
                    lower = self.extreme(node.lower, Side::Upper)?.or(lower);
                    upper = self.extreme(node.upper, Side::Lower)?.or(upper);
                    break;
                }
            }
        }
        Ok((lower, upper))
    }

    fn extreme(&self, mut cursor: Link, side: Side) -> Result<Link, Error> {
        while let Some(index) = cursor {
            let next = self.node(index)?.child(side);
            if next.is_none() {
                break;
            }
            cursor = next;
        }
        Ok(cursor)
    }

    fn node(&self, index: usize) -> Result<Node, Error> {
        self.nodes.get(index).copied().ok_or(Error::RingTopology)
    }

    fn save(&mut self, index: usize, mut node: Node) -> Result<(), Error> {
        node.height = 1 + self.height(node.lower)?.max(self.height(node.upper)?);
        *self.nodes.get_mut(index).ok_or(Error::RingTopology)? = node;
        Ok(())
    }

    fn height(&self, root: Link) -> Result<u8, Error> {
        root.map_or(Ok(0), |index| self.node(index).map(|node| node.height))
    }

    fn rotate(&mut self, index: usize, side: Side) -> Result<usize, Error> {
        let mut node = self.node(index)?;
        let pivot = node.child(side).ok_or(Error::RingTopology)?;
        let mut next = self.node(pivot)?;
        node.set_child(side, next.child(side.opposite()));
        self.save(index, node)?;
        next.set_child(side.opposite(), Some(index));
        self.save(pivot, next)?;
        Ok(pivot)
    }

    fn balance(&mut self, index: usize, mut node: Node) -> Result<usize, Error> {
        let lower = self.height(node.lower)?;
        let upper = self.height(node.upper)?;
        if lower.abs_diff(upper) <= 1 {
            self.save(index, node)?;
            return Ok(index);
        }
        let side = if lower > upper {
            Side::Lower
        } else {
            Side::Upper
        };
        let heavy_id = node.child(side).ok_or(Error::RingTopology)?;
        let heavy = self.node(heavy_id)?;
        if self.height(heavy.child(side.opposite()))? > self.height(heavy.child(side))? {
            node.set_child(side, Some(self.rotate(heavy_id, side.opposite())?));
        }
        self.save(index, node)?;
        self.rotate(index, side)
    }

    fn insert_at(&mut self, root: Link, id: usize) -> Result<usize, Error> {
        let Some(index) = root else {
            self.save(id, Node::default())?;
            return Ok(id);
        };
        let side = if self.edge_order(id, index)?.is_lt() {
            Side::Lower
        } else {
            Side::Upper
        };
        let mut node = self.node(index)?;
        node.set_child(side, Some(self.insert_at(node.child(side), id)?));
        self.balance(index, node)
    }

    fn remove_at(&mut self, root: Link, id: usize) -> Result<Link, Error> {
        let index = root.ok_or(Error::RingTopology)?;
        let mut node = self.node(index)?;
        let side = match self.edge_order(id, index)? {
            Ordering::Less => Side::Lower,
            Ordering::Greater => Side::Upper,
            Ordering::Equal => {
                let (Some(lower), Some(upper)) = (node.lower, node.upper) else {
                    return Ok(node.lower.or(node.upper));
                };
                let (successor, rest) = self.take_lowest(upper)?;
                return self
                    .balance(
                        successor,
                        Node {
                            lower: Some(lower),
                            upper: rest,
                            height: 0,
                        },
                    )
                    .map(Some);
            }
        };
        node.set_child(side, self.remove_at(node.child(side), id)?);
        self.balance(index, node).map(Some)
    }

    fn take_lowest(&mut self, index: usize) -> Result<(usize, Link), Error> {
        let mut node = self.node(index)?;
        let Some(lower) = node.lower else {
            return Ok((index, node.upper));
        };
        let (lowest, rest) = self.take_lowest(lower)?;
        node.lower = rest;
        Ok((lowest, Some(self.balance(index, node)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Error, Node, check_ring};

    type Point = [i32; 2];

    fn turn([ax, ay]: Point, [bx, by]: Point, [cx, cy]: Point) -> i32 {
        (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
    }

    fn on(a: Point, b: Point, p: Point) -> bool {
        turn(a, b, p) == 0
            && a.into_iter()
                .zip(b)
                .zip(p)
                .all(|((a, b), p)| a.min(b) <= p && p <= a.max(b))
    }

    fn simple_by_pairs(ring: &[Point]) -> bool {
        let edges = || {
            ring.iter()
                .copied()
                .zip(ring.iter().copied().cycle().skip(1))
        };
        for (i, (a, b)) in edges().enumerate() {
            for (j, (c, d)) in edges().enumerate().skip(i + 1) {
                if j == i + 1 {
                    if on(a, b, d) || on(c, d, a) {
                        return false;
                    }
                } else if i == 0 && j + 1 == ring.len() {
                    if on(a, b, c) || on(c, d, b) {
                        return false;
                    }
                } else if on(a, b, c)
                    || on(a, b, d)
                    || on(c, d, a)
                    || on(c, d, b)
                    || turn(a, b, c) * turn(a, b, d) < 0 && turn(c, d, a) * turn(c, d, b) < 0
                {
                    return false;
                }
            }
        }
        true
    }

    fn check_orders(prefix: &mut Vec<Point>, remaining: &[Point], totals: &mut [usize; 2]) {
        if remaining.is_empty() {
            let expected = simple_by_pairs(prefix);
            let points: Vec<_> = prefix
                .iter()
                .map(|&[x, y]| [f64::from(x), f64::from(y), 9.0])
                .collect();
            assert_eq!(
                check_ring(&points, Ok([0.0, 0.0, 1.0]), 4096).is_ok(),
                expected,
                "{prefix:?}"
            );
            let [refused, accepted] = totals;
            if expected {
                *accepted += 1;
            } else {
                *refused += 1;
            }
            return;
        }
        for (index, &point) in remaining.iter().enumerate() {
            prefix.push(point);
            let next: Vec<_> = remaining
                .iter()
                .enumerate()
                .filter_map(|(other, &point)| (index != other).then_some(point))
                .collect();
            check_orders(prefix, &next, totals);
            prefix.pop();
        }
    }

    #[test]
    fn exact_sweep_agrees_with_independent_integer_pairs_for_every_order() {
        let mut totals = [0, 0];
        check_orders(
            &mut vec![[0, 0]],
            &[[4, 0], [2, 0], [4, 3], [0, 3], [2, 2], [3, 1]],
            &mut totals,
        );
        let [refused, accepted] = totals;
        assert!(refused > 0 && accepted > 0);
        assert_eq!(refused + accepted, 720);
    }

    #[test]
    fn sweep_reserves_exact_event_and_node_bytes_without_a_vertex_ceiling() {
        let mut points = Vec::new();
        // Long ordinary rectangle with distinct collinear points retained.
        for x in 0..4096 {
            points.push([f64::from(x), 0.0, 2.0]);
        }
        for x in (0..4096).rev() {
            points.push([f64::from(x), 1.0, 2.0]);
        }
        let bytes = points.len() * (size_of::<(usize, [f64; 2])>() + size_of::<Node>());
        assert_eq!(check_ring(&points, Ok([0.0, 0.0, 1.0]), bytes), Ok(()));
        assert_eq!(
            check_ring(&points, Ok([0.0, 0.0, 1.0]), bytes - 1),
            Err(Error::Budget)
        );
    }

    #[test]
    fn sweep_preserves_a_simple_ring_with_many_simultaneously_active_edges() {
        let mut points = vec![[0.0, 0.0, 2.0], [10.0, 0.0, 2.0]];
        for y in (1..2048).step_by(2).map(f64::from) {
            points.extend([
                [10.0, y, 2.0],
                [2.0, y, 2.0],
                [2.0, y + 1.0, 2.0],
                [10.0, y + 1.0, 2.0],
            ]);
        }
        points.extend([[10.0, 2049.0, 2.0], [0.0, 2049.0, 2.0]]);
        let bytes = points.len() * (size_of::<(usize, [f64; 2])>() + size_of::<Node>());
        assert_eq!(check_ring(&points, Ok([0.0, 0.0, 1.0]), bytes), Ok(()));
    }
}
