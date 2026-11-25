/**
 * Sculptor, annotation eraser and MIP jump.
 *
 * The HLD does not define these tools. The local rules are in
 * `.claude/plans/F-093-design.md`. This module does not read pixels,
 * does not compute a polygon area, and does not edit the annotation layer.
 */

type Point = { x: number; y: number };

type Mark = { id: string; x: number; y: number };

/**
 * Move one vertex by the pixel delta. At least three points are required.
 * The caller list is not written.
 */
export function sculptVertex(
  points: readonly Point[],
  index: number,
  originX: number,
  originY: number,
  lastX: number,
  lastY: number,
): readonly Point[] | null {
  if (!Number.isInteger(index) || index < 0 || index >= points.length || points.length < 3) {
    return null;
  }
  if (
    !Number.isFinite(originX) ||
    !Number.isFinite(originY) ||
    !Number.isFinite(lastX) ||
    !Number.isFinite(lastY)
  ) {
    return null;
  }
  const dx = lastX - originX;
  const dy = lastY - originY;
  const moved: Point[] = [];
  for (let cursor = 0; cursor < points.length; cursor += 1) {
    const point = points[cursor];
    if (point === undefined || !Number.isFinite(point.x) || !Number.isFinite(point.y)) {
      return null;
    }
    if (cursor === index) {
      const x = point.x + dx;
      const y = point.y + dy;
      if (!Number.isFinite(x) || !Number.isFinite(y)) {
        return null;
      }
      moved.push({ x, y });
    } else {
      moved.push({ x: point.x, y: point.y });
    }
  }
  return moved;
}

/**
 * The nearest mark at a distance no greater than the radius. An equal
 * distance keeps the earlier mark. The mark is not removed.
 */
export function eraseNearest(
  marks: readonly Mark[],
  x: number,
  y: number,
  radius: number,
): string | null {
  if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(radius) || !(radius > 0)) {
    return null;
  }
  const limit = radius * radius;
  if (!Number.isFinite(limit)) {
    return null;
  }
  let bestId: string | null = null;
  let bestDistance = limit;
  for (const mark of marks) {
    if (typeof mark.id !== "string" || mark.id.length === 0) {
      return null;
    }
    if (!Number.isFinite(mark.x) || !Number.isFinite(mark.y)) {
      return null;
    }
    const dx = mark.x - x;
    const dy = mark.y - y;
    const distance = dx * dx + dy * dy;
    if (!Number.isFinite(distance)) {
      return null;
    }
    if (distance <= limit && (bestId === null || distance < bestDistance)) {
      bestId = mark.id;
      bestDistance = distance;
    }
  }
  return bestId;
}

/**
 * Whether the click sits within the radius of a mark's drawn geometry,
 * the eraser's per-kind near test, F-284 Scope 1. The points are the
 * mark's client CSS px points the page mapped through `imageToClient`,
 * so the function converts nothing. Per kind:
 *
 * - probe and text, the nearest point, PS3.3 C.18.6.1.2 POINT
 * - length, arrow and height, the segments of consecutive pairs, the
 *   arrow's shaft only, PS3.3 C.18.6.1.2 POLYLINE
 * - angle, the two arms of its three points
 * - bidirectional and cobb, the two segments of two pairs each
 * - rect, the four edges of its corners
 * - contour, spline and livewire, the drawn polygon path, closed back
 *   to the first point
 * - circle and etdrs, the analytic distance to the circle's outline,
 *   the centre then a rim point, PS3.3 C.18.6.1.2 CIRCLE, the ETDRS
 *   outer ring being the 3 mm circle of OUTER_RADIUS_MM
 * - ellipse, the analytic distance to the outline measured along the
 *   ray from the centre through the click, which is exact on both
 *   axes, from four pairs, major endpoints then minor, PS3.3
 *   C.18.6.1.2 ELLIPSE
 *
 * An equal distance is near. Non-finite input, a non-positive radius, a
 * wrong point count for the kind, an unknown kind, and a circle or
 * ellipse with a zero axis refuse with null. The mark is not removed.
 */
export type MarkNearKind =
  | "probe"
  | "text"
  | "length"
  | "arrow"
  | "height"
  | "bidirectional"
  | "angle"
  | "cobb"
  | "rect"
  | "contour"
  | "spline"
  | "livewire"
  | "circle"
  | "ellipse"
  | "etdrs";

/**
 * The shortest distance from the point to the segment. A zero-length
 * segment measures the distance to its point.
 */
function segmentDistance(
  ax: number,
  ay: number,
  bx: number,
  by: number,
  x: number,
  y: number,
): number {
  const dx = bx - ax;
  const dy = by - ay;
  const length2 = dx * dx + dy * dy;
  let t = length2 === 0 ? 0 : ((x - ax) * dx + (y - ay) * dy) / length2;
  if (t < 0) {
    t = 0;
  }
  if (t > 1) {
    t = 1;
  }
  return Math.hypot(x - (ax + t * dx), y - (ay + t * dy));
}

/**
 * The shortest distance to the segments of consecutive pairs, closed
 * back to the first point when closed is set.
 */
function chainDistance(
  points: readonly Point[],
  x: number,
  y: number,
  closed: boolean,
): number | null {
  let best = Number.POSITIVE_INFINITY;
  const last = closed ? points.length : points.length - 1;
  for (let cursor = 0; cursor < last; cursor += 1) {
    const a = points[cursor];
    const b = points[(cursor + 1) % points.length];
    if (a === undefined || b === undefined) {
      return null;
    }
    const distance = segmentDistance(a.x, a.y, b.x, b.y, x, y);
    if (distance < best) {
      best = distance;
    }
  }
  return best;
}

/**
 * The shortest distance to the segments of disjoint pairs, first with
 * second, third with fourth.
 */
function pairDistance(points: readonly Point[], x: number, y: number): number | null {
  let best = Number.POSITIVE_INFINITY;
  for (let cursor = 0; cursor + 1 < points.length; cursor += 2) {
    const a = points[cursor];
    const b = points[cursor + 1];
    if (a === undefined || b === undefined) {
      return null;
    }
    const distance = segmentDistance(a.x, a.y, b.x, b.y, x, y);
    if (distance < best) {
      best = distance;
    }
  }
  return best;
}

/**
 * The distance from the click to the ellipse's outline along the ray
 * from the centre through the click, exact on both axes. From the
 * centre it is the minor semi-axis. The first pair is the major axis,
 * the second the minor, so the minor's direction is unused and its
 * length is the second semi-axis.
 */
function ellipseDistance(points: readonly Point[], x: number, y: number): number | null {
  const m0 = points[0];
  const m1 = points[1];
  const n0 = points[2];
  const n1 = points[3];
  if (m0 === undefined || m1 === undefined || n0 === undefined || n1 === undefined) {
    return null;
  }
  const vx = m1.x - m0.x;
  const vy = m1.y - m0.y;
  const major = Math.hypot(vx, vy);
  const minor = Math.hypot(n1.x - n0.x, n1.y - n0.y);
  if (!(major > 0) || !(minor > 0)) {
    return null;
  }
  const a = major / 2;
  const b = minor / 2;
  const cosine = vx / major;
  const sine = vy / major;
  const dx = x - (m0.x + m1.x) / 2;
  const dy = y - (m0.y + m1.y) / 2;
  const ex = dx * cosine + dy * sine;
  const ey = -dx * sine + dy * cosine;
  const s = Math.hypot(ex / a, ey / b);
  if (s === 0) {
    return Math.min(a, b);
  }
  return (Math.hypot(dx, dy) * Math.abs(s - 1)) / s;
}

function inRadius(distance: number | null, radius: number): boolean | null {
  if (distance === null) {
    return null;
  }
  return distance <= radius;
}

export function markNearGeometry(
  points: readonly Point[],
  kind: MarkNearKind,
  x: number,
  y: number,
  radius: number,
): boolean | null {
  if (!Number.isFinite(x) || !Number.isFinite(y) || !Number.isFinite(radius) || !(radius > 0)) {
    return null;
  }
  if (points.length === 0) {
    return null;
  }
  for (const point of points) {
    if (point === undefined || !Number.isFinite(point.x) || !Number.isFinite(point.y)) {
      return null;
    }
  }
  switch (kind) {
    case "probe":
    case "text": {
      let best = Number.POSITIVE_INFINITY;
      for (const point of points) {
        const distance = Math.hypot(point.x - x, point.y - y);
        if (distance < best) {
          best = distance;
        }
      }
      return best <= radius;
    }
    case "length":
    case "arrow":
    case "height":
      return points.length === 2 ? inRadius(chainDistance(points, x, y, false), radius) : null;
    case "angle":
      return points.length === 3 ? inRadius(chainDistance(points, x, y, false), radius) : null;
    case "bidirectional":
    case "cobb":
      return points.length === 4 ? inRadius(pairDistance(points, x, y), radius) : null;
    case "rect":
      return points.length === 4 ? inRadius(chainDistance(points, x, y, true), radius) : null;
    case "contour":
    case "spline":
    case "livewire":
      return points.length >= 2 ? inRadius(chainDistance(points, x, y, true), radius) : null;
    case "circle":
    case "etdrs": {
      if (points.length !== 2) {
        return null;
      }
      const centre = points[0];
      const rim = points[1];
      if (centre === undefined || rim === undefined) {
        return null;
      }
      const rimRadius = Math.hypot(rim.x - centre.x, rim.y - centre.y);
      if (!(rimRadius > 0)) {
        return null;
      }
      return Math.abs(Math.hypot(x - centre.x, y - centre.y) - rimRadius) <= radius;
    }
    case "ellipse":
      return points.length === 4 ? inRadius(ellipseDistance(points, x, y), radius) : null;
    default:
      return null;
  }
}

/**
 * The earlier index of the maximum sample. An empty list or a non-finite
 * sample is refused. The samples are caller numbers.
 */
export function mipIndex(samples: readonly number[]): number | null {
  const first = samples[0];
  if (first === undefined || !Number.isFinite(first)) {
    return null;
  }
  let best = first;
  let index = 0;
  for (let cursor = 1; cursor < samples.length; cursor += 1) {
    const sample = samples[cursor];
    if (sample === undefined || !Number.isFinite(sample)) {
      return null;
    }
    if (sample > best) {
      best = sample;
      index = cursor;
    }
  }
  return index;
}
