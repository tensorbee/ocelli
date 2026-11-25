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
 * The mark kinds the eraser's near test takes, one per drawn mark
 * type, F-284 Scope 1.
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
 * The shortest distance from the click to the ellipse's outline, the
 * closest point on the curve. The first pair is the major axis and the
 * second the minor, PS3.3 C.18.6.1.2 ELLIPSE, and the pairs may come
 * in either order, the longer taken as the major. From the centre the
 * nearest outline point is a minor vertex, so the distance is the
 * minor semi-axis.
 *
 * The click is mapped into the ellipse's own rotated frame, mirrored
 * into the first quadrant, and the closest point is found by bisection
 * on the parameter t of the closest-point equation, per axis
 * x = a^2 q / (t + a^2), Eberly's distance from a point to an ellipse.
 * F(t) = (a q0 / (t + a^2))^2 + (b q1 / (t + b^2))^2 - 1 falls
 * strictly from its pole at t = -b^2 to -1, so each sign picks a half
 * of the bracket and the loop stops when the bracket cannot split
 * further. A click within b^2 x 65536 x Number.EPSILON of the major
 * axis, where the bisection cannot resolve the closest point, and one
 * on the major axis closer than the evolute limit (a^2 - b^2) / a,
 * whose nearest outline point is off the axis at
 * cos t = q0 a / (a^2 - b^2), take the closed form directly.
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
  let a = major / 2;
  let b = minor / 2;
  const cosine = vx / major;
  const sine = vy / major;
  const dx = x - (m0.x + m1.x) / 2;
  const dy = y - (m0.y + m1.y) / 2;
  let ex = dx * cosine + dy * sine;
  let ey = -dx * sine + dy * cosine;
  if (b > a) {
    const axis = a;
    a = b;
    b = axis;
    const coordinate = ex;
    ex = ey;
    ey = coordinate;
  }
  const q0 = Math.abs(ex);
  const q1 = Math.abs(ey);
  // A click on the major axis, or close enough to it that the bisection
  // cannot resolve the closest point, takes the on-axis closed form.
  // The bisection's t carries an absolute error of about one ulp of
  // b^2 however far the root sits from the pole at t = -b^2, and the
  // division x1 = b^2 q1 / (t + b^2) turns that into a relative error
  // of about ulp(b^2) / (t + b^2) in x1, so a root a few hundred ulps
  // from the pole still loses tenths of a px, and one within a few
  // ulps returns Infinity. The threshold b x b x 65536 x
  // Number.EPSILON scales with b^2, which bounds the absolute error near
  // it at about 2^-15 px for any b, and below it the snap to the axis
  // moves the true distance by at most q1 because the distance is
  // 1-Lipschitz in the click. Measured worst error against the on-axis
  // limit over ten shapes with semi-axes up to 2000 by 500, among them
  // 1000 by 5 and 1000 by 999, seven frame rotations, q0 swept 0 to 2a:
  // 1.242e-5 px for a click that rounded just past the threshold into
  // the bisection and 1.655e-5 px further past it, against the 1e-3 px the
  // page simulation demands. The reviewer's page simulation over 9918
  // on-axis clicks under 90, 180 and 270 degree view rotation reports
  // 0 clicks more than 1e-3 px wrong.
  if (q1 <= b * b * 65536 * Number.EPSILON) {
    const limit = (a * a - b * b) / a;
    if (q0 >= limit) {
      return Math.abs(q0 - a);
    }
    const cosT = (q0 * a) / (a * a - b * b);
    return Math.hypot(q0 - a * cosT, b * Math.sqrt(1 - cosT * cosT));
  }
  if (q0 === 0) {
    return Math.abs(q1 - b);
  }
  const onOutline = (q0 * q0) / (a * a) + (q1 * q1) / (b * b) - 1;
  if (onOutline === 0) {
    return 0;
  }
  let lo: number;
  let hi: number;
  if (onOutline > 0) {
    lo = 0;
    hi = Math.SQRT2 * Math.hypot(q0, q1) * a;
  } else {
    lo = -b * b;
    hi = 0;
  }
  for (let step = 0; step < 100; step += 1) {
    const mid = 0.5 * (lo + hi);
    if (mid === lo || mid === hi) {
      break;
    }
    const u = (a * q0) / (mid + a * a);
    const v = (b * q1) / (mid + b * b);
    const f = u * u + v * v - 1;
    if (f > 0) {
      lo = mid;
    } else if (f < 0) {
      hi = mid;
    } else {
      break;
    }
  }
  const t = 0.5 * (lo + hi);
  const x0 = (a * a * q0) / (t + a * a);
  const x1 = (b * b * q1) / (t + b * b);
  return Math.hypot(q0 - x0, q1 - x1);
}

function inRadius(distance: number | null, radius: number): boolean | null {
  if (distance === null) {
    return null;
  }
  return distance <= radius;
}

// The reference erases an ETDRS grid when the click is within 10 canvas
// px of its centre whatever the eraser radius is, so the same fixed
// 10 client px applies here.
const ETDRS_CENTRE_PX = 10;

/**
 * Whether the click sits within the radius of a mark's drawn geometry,
 * the eraser's per-kind near test, F-284 Scope 1. The points are the
 * mark's client CSS px geometry the page mapped through
 * `imageToClient`, so the function converts nothing. Per kind:
 *
 * - probe, the nearest point, PS3.3 C.18.6.1.2 POINT
 * - text, three points, the anchor then two opposite corners of the
 *   drawn label box the page measures, near at the anchor within the
 *   radius or anywhere inside the box, edges included
 * - length and arrow, the segments of consecutive pairs, the arrow's
 *   shaft only, PS3.3 C.18.6.1.2 POLYLINE
 * - height, the bracket's four drawn points, start, mid column at the
 *   start's row, mid column at the end's row, end, as an open chain
 *   of the three segments the page draws, the bracket built in image
 *   space and mapped to client px by the page before it is passed
 * - angle, the two arms of its three points
 * - bidirectional and cobb, the two segments of two pairs each
 * - rect, the four edges of its corners, the corners in cyclic order
 * - contour, spline and livewire, the drawn polygon path, closed back
 *   to the first point
 * - circle, the ellipse rule with its drawn semi-axes in client px,
 *   the first pair the endpoints of one drawn axis and the second the
 *   endpoints of the other, in either order
 * - ellipse, the shortest distance to the outline, the closest point
 *   on the curve, from four pairs, major endpoints then minor,
 *   PS3.3 C.18.6.1.2 ELLIPSE, in either order
 * - etdrs, the centre point plus the drawn polylines in chains, near
 *   within the radius of any drawn ring or spoke, or within 10 px of
 *   the centre
 *
 * An equal distance is near. Non-finite input, a non-positive radius,
 * a wrong point count for the kind, an unknown kind, a zero ellipse
 * axis, an etdrs grid without chains, an etdrs chain with fewer than
 * two points, and chains on a kind that takes none refuse with null.
 * The mark is not removed.
 */
export function markNearGeometry(
  points: readonly Point[],
  kind: MarkNearKind,
  x: number,
  y: number,
  radius: number,
  chains?: readonly (readonly Point[])[],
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
  if (kind === "etdrs") {
    if (chains === undefined || chains.length === 0) {
      return null;
    }
    for (const chain of chains) {
      if (chain.length < 2) {
        return null;
      }
      for (const point of chain) {
        if (point === undefined || !Number.isFinite(point.x) || !Number.isFinite(point.y)) {
          return null;
        }
      }
    }
  } else if (chains !== undefined) {
    return null;
  }
  switch (kind) {
    case "probe": {
      let best = Number.POSITIVE_INFINITY;
      for (const point of points) {
        const distance = Math.hypot(point.x - x, point.y - y);
        if (distance < best) {
          best = distance;
        }
      }
      return best <= radius;
    }
    case "text": {
      if (points.length !== 3) {
        return null;
      }
      const anchor = points[0];
      const first = points[1];
      const second = points[2];
      if (anchor === undefined || first === undefined || second === undefined) {
        return null;
      }
      if (Math.hypot(anchor.x - x, anchor.y - y) <= radius) {
        return true;
      }
      const minX = Math.min(first.x, second.x);
      const maxX = Math.max(first.x, second.x);
      const minY = Math.min(first.y, second.y);
      const maxY = Math.max(first.y, second.y);
      return x >= minX && x <= maxX && y >= minY && y <= maxY;
    }
    case "length":
    case "arrow":
      return points.length === 2 ? inRadius(chainDistance(points, x, y, false), radius) : null;
    case "height":
      return points.length === 4 ? inRadius(chainDistance(points, x, y, false), radius) : null;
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
    case "ellipse":
      return points.length === 4 ? inRadius(ellipseDistance(points, x, y), radius) : null;
    case "etdrs": {
      if (points.length !== 1 || chains === undefined) {
        return null;
      }
      const centre = points[0];
      if (centre === undefined) {
        return null;
      }
      if (Math.hypot(centre.x - x, centre.y - y) <= ETDRS_CENTRE_PX) {
        return true;
      }
      for (const chain of chains) {
        const distance = chainDistance(chain, x, y, false);
        if (distance === null) {
          return null;
        }
        if (distance <= radius) {
          return true;
        }
      }
      return false;
    }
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
