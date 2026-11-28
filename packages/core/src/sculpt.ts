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

// The sculptor push, F-284 Scope 2. It ports the reference walk of the
// pinned @cornerstonejs/tools 5.8.2 SculptorTool.js (MIT, in bounds),
// sculpt 97-151, intersect 152-211, interpolatePoints 212-234,
// getContourSelections 235-272 and selectFreehandTool 369-388, with the
// CircleSculptCursor.js edge rule 50-57, and applies this plan's
// departures. Everything is client CSS px, the page maps the ring in
// through imageToClient and maps the result back through clientToImage,
// so nothing converts here.

const TAU = Math.PI * 2;

// The reference's literal arc step, 0.25 rad per sample
// (SculptorTool.js 229).
const ARC_STEP_RAD = 0.25;

/**
 * One in or out crossing of the cursor circle, the reference's
 * intersection record. The angle is the reference's edge angle, taken
 * from the circle centre to the crossing segment's midpoint
 * (CircleSculptCursor.js 50-57), not from a true circle and segment
 * intersection. relIndex is the exit's index unwrapped past the ring's
 * end (SculptorTool.js 253-254), set by the pairing, read by the seam.
 */
export type SculptIntersection = {
  isEnter: boolean;
  index: number;
  angle: number;
  relIndex?: number;
};

/**
 * The signed area of a closed ring, the reference's getSignedArea
 * (utilities/math/polyline/getSignedArea.js 11-17). Positive is the
 * clockwise winding the reference stores every closed contour with.
 */
function ringSignedArea(points: readonly { x: number; y: number }[]): number {
  const ref = points[0];
  if (points.length < 3 || ref === undefined) {
    return 0;
  }
  let area = 0;
  for (let i = 0; i < points.length; i += 1) {
    const p1 = points[i];
    const p2 = points[i === points.length - 1 ? 0 : i + 1];
    if (p1 === undefined || p2 === undefined) {
      return 0;
    }
    area += (p1.x - ref.x) * (p2.y - ref.y) - (p1.y - ref.y) * (p2.x - ref.x);
  }
  return area * 0.5;
}

/**
 * Whether the point sits inside the closed ring, the even-odd ray cast
 * along x. This is a stated departure from the reference's
 * containsPoint call (SculptorTool.js 384-386): there the option
 * closed is set true, which in containsPoint.js only means the
 * polyline already repeats its first point, so its last tested edge
 * stops at length - 2 and the closing edge from the last vertex to
 * the first is never tested. This test counts every edge of the
 * closed ring, the closing one included, which is the containment a
 * closed ring actually has. The departure is measurable: for the
 * fixture row's third ring the reference's call returns false for the
 * press at the centre and would push over the far side, shrinking the
 * region, where counting the closing edge calls that press internal
 * and the push grows it, the reading the row's third case requires
 * and the better answer for a press inside the contour.
 */
function ringContains(
  points: readonly { x: number; y: number }[],
  x: number,
  y: number,
): boolean {
  if (points.length < 3) {
    return false;
  }
  let crossings = 0;
  const length = points.length;
  for (let i = 0; i < length; i += 1) {
    const p1 = points[i];
    const p2 = points[(i + 1) % length];
    if (p1 === undefined || p2 === undefined) {
      return false;
    }
    const maxX = p1.x >= p2.x ? p1.x : p2.x;
    const minY = p1.y <= p2.y ? p1.y : p2.y;
    const maxY = p1.y >= p2.y ? p1.y : p2.y;
    if (x <= maxX && y >= minY && y < maxY) {
      const intersects =
        p1.x === p2.x || x <= ((y - p1.y) * (p2.x - p1.x)) / (p2.y - p1.y) + p1.x;
      if (intersects) {
        crossings += 1;
      }
    }
  }
  return crossings % 2 === 1;
}

/**
 * The source points from start to end, wrapping past the ring's end,
 * the reference's pushArr (SculptorTool.js 475-482).
 */
function pushRange(
  dest: { x: number; y: number }[],
  src: readonly { x: number; y: number }[],
  start: number,
  end: number,
): void {
  let last = end;
  if (last < start) {
    last += src.length;
  }
  for (let i = start; i < last; i += 1) {
    const point = src[i % src.length];
    if (point !== undefined) {
      dest.push(point);
    }
  }
}

/**
 * The walk's crossings, the reference's intersect (SculptorTool.js
 * 152-211) for a closed ring. Each transition between in and out takes
 * its angle from the centre to the crossing segment's midpoint. A
 * vertex exactly on the circle counts as out, the reference's strict
 * isInCursor (CircleSculptCursor.js 72-74).
 */
function walkIntersections(
  points: readonly { x: number; y: number }[],
  x: number,
  y: number,
  radius: number,
): SculptIntersection[] {
  const result: SculptIntersection[] = [];
  const length = points.length;
  let lastIn = false;
  for (let i = 0; i <= length; i += 1) {
    const point = points[i % length];
    if (point === undefined) {
      return [];
    }
    const inCursor = Math.hypot(point.x - x, point.y - y) < radius;
    if (i === 0) {
      lastIn = inCursor;
      continue;
    }
    if (lastIn === inCursor) {
      continue;
    }
    lastIn = inCursor;
    const previous = points[i - 1];
    if (previous === undefined) {
      return [];
    }
    result.push({
      isEnter: inCursor,
      // The unwrapped walk index, length at the wrap, the reference's
      // own record (SculptorTool.js 204). The selection sort and the
      // merge test read it raw, so a wrap entry must sort last.
      index: i,
      angle: Math.atan2((previous.y + point.y) / 2 - y, (previous.x + point.x) / 2 - x),
    });
  }
  return result;
}

/**
 * The pairing, the reference's findNext (SculptorTool.js 284-309). An
 * unset lastAngle of negative infinity gives a NaN relative angle, so
 * the first matching crossing in walk order is taken, the reference's
 * own quirk, kept as it stands. A single remaining crossing is returned
 * without the isEnter test, also the reference's.
 */
function findNextIntersection(
  intersections: SculptIntersection[],
  lastAngle: number,
  isEnter: boolean,
): SculptIntersection | null {
  if (intersections.length === 1) {
    const only = intersections[0];
    if (only === undefined) {
      return null;
    }
    intersections.splice(0, 1);
    return only;
  }
  let foundIndex = -1;
  let found: SculptIntersection | undefined;
  let testAngle: number | undefined;
  for (let i = 0; i < intersections.length; i += 1) {
    const intersection = intersections[i];
    if (intersection === undefined || intersection.isEnter !== isEnter) {
      continue;
    }
    const relativeAngle = (intersection.angle - lastAngle + TAU) % TAU;
    if (foundIndex < 0 || relativeAngle < (testAngle as number)) {
      foundIndex = i;
      found = intersection;
      testAngle = relativeAngle;
    }
  }
  if (found === undefined || foundIndex < 0) {
    return null;
  }
  intersections.splice(foundIndex, 1);
  return found;
}

/**
 * The merge test, the reference's findMergeable (SculptorTool.js
 * 273-283). The first later selection whose entry index has reached the
 * test selection's last exit's relIndex is spliced out and returned.
 */
function findMergeableSelection(
  selections: SculptIntersection[][],
  selection: SculptIntersection[],
  from: number,
): SculptIntersection[] | null {
  const end = selection[selection.length - 1];
  if (end === undefined || end.relIndex === undefined) {
    return null;
  }
  for (let i = from + 1; i < selections.length; i += 1) {
    const later = selections[i];
    const enter = later?.[0];
    if (later !== undefined && enter !== undefined && enter.index >= end.relIndex) {
      selections.splice(i, 1);
      return later;
    }
  }
  return null;
}

/**
 * The pairing, the reference's getContourSelections (SculptorTool.js
 * 235-272). Crossings are paired by angle, exits are unwrapped to
 * relIndex, the selections are sorted by entry index and merged when
 * one selection's entry has reached the previous one's last exit.
 */
function pairSelections(
  intersections: SculptIntersection[],
  pointLength: number,
): SculptIntersection[][] {
  const result: SculptIntersection[][] = [];
  const enterLength = intersections.length / 2;
  if (!enterLength || intersections.length % 2) {
    return result;
  }
  // The reference initialises lastAngle once and never reassigns it
  // (SculptorTool.js 241), so the entry pairing falls through the NaN
  // relative angle to walk order. Kept as it stands.
  const lastAngle = Number.NEGATIVE_INFINITY;
  const remaining = intersections.slice();
  for (let enterCount = 0; enterCount < enterLength; enterCount += 1) {
    const enter = findNextIntersection(remaining, lastAngle, true);
    if (enter === null) {
      continue;
    }
    const exit = findNextIntersection(remaining, enter.angle, false);
    if (exit === null) {
      continue;
    }
    exit.relIndex = exit.relIndex || (exit.index < enter.index ? exit.index + pointLength : exit.index);
    result.push([enter, exit]);
  }
  result.sort((a, b) => (a[0]?.index ?? 0) - (b[0]?.index ?? 0));
  for (let i = 0; i < result.length - 1; ) {
    const selection = result[i];
    const mergeable = selection === undefined ? null : findMergeableSelection(result, selection, i);
    if (selection !== undefined && mergeable !== null) {
      selection.push(...mergeable);
    } else {
      i += 1;
    }
  }
  return result;
}

/**
 * The arc samples for one exit, the reference's interpolatePoints
 * (SculptorTool.js 212-234) for a closed ring. An external push takes
 * aeAlt, an internal push the increasing arc, the plan's both arc
 * branches. The samples run from a0 to ae in count + 1 steps of at most
 * ARC_STEP_RAD, both ends included, on the cursor circle. Returns false
 * when the entry and exit angles are equal under the gap guard below,
 * where the reference's step division is 0 / 0 and this plan's push is
 * a no-op. The guard decides the no-op before ae is chosen, and after
 * it the step count cannot be zero: the guard leaves the gap above
 * 1e-5 and below 2 pi minus 1e-5, the internal arc walks the gap
 * itself and the external arc walks 2 pi minus the gap, so either span
 * exceeds 1e-5 rad and the ceil over ARC_STEP_RAD is at least 1. The
 * reference's interpolatePoints has no count 0 branch and no angle
 * guard, at count 0 its loop divides 0 by 0 and gives NaN.
 * The lead ruling for review pass 2 departs from the reference, which
 * compares the angles exactly and has no angle guard: angles whose gap
 * measured modulo 2 pi is at most 1e-5 rad, isEqual's tolerance, are
 * equal and the push is a no-op, so a gap wrapping across 0 and 2 pi
 * counts too. A zero-length entry to exit span pushes no samples, the
 * reference's isEqual guard at 217-219, whose isEqual tolerance is 1e-5,
 * so the guard here is the same tolerance and not exact equality.
 */
function pushArcSamples(
  dest: { x: number; y: number }[],
  enter: SculptIntersection,
  exit: SculptIntersection,
  points: readonly { x: number; y: number }[],
  external: boolean,
  x: number,
  y: number,
  radius: number,
): boolean {
  const p0 = points[enter.index % points.length];
  const p1 = points[exit.index % points.length];
  if (p0 === undefined || p1 === undefined) {
    return true;
  }
  // The reference's isEqual guard (SculptorTool.js 217) with isEqual's
  // 1e-5 tolerance, not exact equality.
  if (Math.hypot(p1.x - p0.x, p1.y - p0.y) <= 1e-5) {
    return true;
  }
  const a0 = (enter.angle + TAU) % TAU;
  const a1 = (exit.angle + TAU) % TAU;
  // The equal-angle no-op, the lead ruling for review pass 2, decided
  // before ae is chosen. The reference compares the angles exactly and
  // has no angle guard: the ruling's gap, measured modulo 2 pi so a gap
  // wrapping across 0 and 2 pi counts, of at most 1e-5 rad, isEqual's
  // tolerance, makes the push a no-op.
  const gap = (a1 - a0 + TAU) % TAU;
  if (gap <= 1e-5 || gap >= TAU - 1e-5) {
    return false;
  }
  let ae = a1 < a0 ? a1 + TAU : a1;
  const aeAlt = a1 > a0 ? a1 - TAU : a1;
  if (external) {
    ae = aeAlt;
  }
  const count = Math.ceil(Math.abs(a0 - ae) / ARC_STEP_RAD);
  // No count 0 branch: the gap guard above leaves both arc spans above
  // 1e-5 rad, so the count is at least 1. The reference has no count 0
  // branch either, at count 0 its loop divides 0 by 0, and its isEqual
  // only guards a point length with a 1e-5 tolerance.
  for (let i = 0; i <= count; i += 1) {
    const a = (a0 * (count - i) + i * ae) / count;
    dest.push({ x: x + Math.cos(a) * radius, y: y + Math.sin(a) * radius });
  }
  return true;
}

/**
 * The seam the every-selection-skipped no-op is tested through, the
 * reference's selection processing loop (SculptorTool.js 122-150) for a
 * closed ring. It takes the paired selections directly, so the test can
 * drive selections no walk produces, and it is not exported from
 * index.ts. Each selection's vertices inside the circle are replaced by
 * the arc samples, the selections before and after are spliced in from
 * the unwrapped indices, and when more than one selection is given, one
 * whose result has negative signed area is skipped, the reference's
 * internal-area guard at 137-143. The first surviving selection's ring
 * is returned, null when every selection is skipped or an arc is an
 * equal-angle no-op. The caller list is not written.
 */
export function sculptApplySelections(
  points: readonly { x: number; y: number }[],
  selections: readonly (readonly SculptIntersection[])[],
  external: boolean,
  x: number,
  y: number,
  radius: number,
): readonly { x: number; y: number }[] | null {
  const multiple = selections.length > 1;
  for (const selection of selections) {
    const lastExit = selection[selection.length - 1];
    if (lastExit === undefined || lastExit.relIndex === undefined || !Number.isFinite(lastExit.relIndex)) {
      return null;
    }
    const newPoints: { x: number; y: number }[] = [];
    let lastIndex = lastExit.relIndex;
    let lastEnter: SculptIntersection | undefined;
    for (const intersection of selection) {
      if (intersection.isEnter) {
        pushRange(newPoints, points, lastIndex, intersection.index);
        lastEnter = intersection;
      } else {
        if (lastEnter === undefined) {
          return null;
        }
        if (!pushArcSamples(newPoints, lastEnter, intersection, points, external, x, y, radius)) {
          return null;
        }
      }
      lastIndex = intersection.index;
    }
    if (multiple && ringSignedArea(newPoints) < 0) {
      continue;
    }
    return newPoints;
  }
  return null;
}

/**
 * Drops any point closer than minSpacing client px to the last kept
 * point, the later point of the pair going and the predecessor kept.
 * This runs on the clockwise working copy before it is reversed back to
 * the note's drawn order. minSpacing is this plan's own floor, the
 * caller-supplied argument, 1 client px in the page: 5.8.2 never reads
 * a spacing floor, minSpacing reaches only getMaxSpacing
 * (SculptorTool.js 107), and the sculptData.maxSpacing it stores is
 * never read, while the uncalled interpolatePointsWithinMaxSpacing
 * (SculptorTool.js 310-321) takes its own spacing argument, so the
 * reference runs no spacing pass over the pushed points and never
 * compares the ring's last point with its first. That uncalled
 * helper's pair walk is the only adjacent-pair spacing walk in the
 * file and it would wrap through contourIndex
 * (SculptorTool.js 314, 483-485), but with no caller it decides
 * nothing, so there is no reference reading for the closing pair to
 * follow and the pass stays linear over the indices, the first point
 * having no predecessor in it. A negative minSpacing drops nothing.
 */
export function dropBelowSpacing(
  points: readonly { x: number; y: number }[],
  minSpacing: number,
): { x: number; y: number }[] {
  const kept: { x: number; y: number }[] = [];
  let last: { x: number; y: number } | undefined;
  for (const point of points) {
    if (last === undefined || Math.hypot(point.x - last.x, point.y - last.y) >= minSpacing) {
      kept.push(point);
      last = point;
    }
  }
  return kept;
}

/**
 * The image extent in the rule's own client px, the bounds the pushed
 * points are clamped to before the spacing pass, the lead ruling after
 * review pass 3, D1. The page maps the image rectangle's four corners
 * through imageToClient and passes their bounds, so the rule clamps in the
 * space it works in and the extent stays the image's, Columns (0028,0011)
 * and Rows (0028,0010) of PS3.3 C.7.6.3.
 */
export type SculptExtent = {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
};

/**
 * Whether the press's cursor centre sits outside the closed ring, the
 * sculptor's external decision, the lead ruling after review pass 3, D1:
 * taken once at the press and kept for the whole drag, as the radius is,
 * so a boundary clamped on the image edge never turns an outward drag into
 * a bite back into the region. True is external, false internal. The
 * even-odd ray cast of the ring decides, the winding's direction
 * irrelevant. Non-finite input or a ring of fewer than three points
 * refuses with null. The caller list is not written.
 */
export function sculptExternal(
  points: readonly { x: number; y: number }[],
  x: number,
  y: number,
): boolean | null {
  if (!Number.isFinite(x) || !Number.isFinite(y)) {
    return null;
  }
  if (points.length < 3) {
    return null;
  }
  for (const point of points) {
    if (point === undefined || !Number.isFinite(point.x) || !Number.isFinite(point.y)) {
      return null;
    }
  }
  return !ringContains(points, x, y);
}

/**
 * The sculptor push, F-284 Scope 2. The points are the mark's closed
 * ring in client CSS px, x and y the cursor circle's client centre and
 * radius its client radius, and minSpacing the caller's spacing floor,
 * 1 client px in the page. external is the press's own external or
 * internal decision, the page's sculptExternal read at the press and kept
 * for the whole drag, the lead ruling after review pass 3, D1, and extent
 * the image extent in client px the pushed points are clamped to. Both
 * are required, the lead ruling after review pass 4, S1, so a caller
 * driving a drag cannot fall back to a per-move containment decision or
 * to an unclamped push. Returns the pushed ring, or null
 * when nothing changed and no history entry is committed, which covers
 * the refusals, a push whose ring never crosses the cursor circle, with
 * no vertex within the radius or with every vertex within it, the
 * equal-angle no-op, an entry and exit angle whose gap, measured
 * modulo 2 pi, is at most 1e-5 rad, isEqual's tolerance, which is a
 * departure, the reference comparing the angles exactly, the
 * every-selection-skipped no-op, a push whose result would keep fewer
 * than three points, the lead ruling for review pass 3, a stated
 * departure, the reference returning such a ring, and an extent whose
 * bounds are not finite or crossed.
 *
 * Before the walk the ring is normalised clockwise by its signed area,
 * this plan's departure, and the result is reversed back to the note's
 * drawn order. Crossings are paired by angle and merged as the reference
 * does. The pushed points are clamped to the extent before the minSpacing
 * drop runs on the clockwise working copy, the lead ruling after review
 * pass 3, D1, so a boundary pushed past the image edge clamps onto it
 * first and no two returned points sit under the spacing limit, where a
 * clamp after the drop would leave both. Non-finite input, a
 * non-positive radius, a ring of fewer than three points and a
 * non-finite minSpacing refuse with null. The caller list is not
 * written.
 */
export function sculptPush(
  points: readonly { x: number; y: number }[],
  x: number,
  y: number,
  radius: number,
  minSpacing: number,
  external: boolean,
  extent: SculptExtent,
): readonly { x: number; y: number }[] | null {
  if (
    !Number.isFinite(x) ||
    !Number.isFinite(y) ||
    !Number.isFinite(radius) ||
    !(radius > 0) ||
    !Number.isFinite(minSpacing)
  ) {
    return null;
  }
  if (
    !Number.isFinite(extent.minX) ||
    !Number.isFinite(extent.minY) ||
    !Number.isFinite(extent.maxX) ||
    !Number.isFinite(extent.maxY) ||
    extent.minX > extent.maxX ||
    extent.minY > extent.maxY
  ) {
    return null;
  }
  if (points.length < 3) {
    return null;
  }
  for (const point of points) {
    if (point === undefined || !Number.isFinite(point.x) || !Number.isFinite(point.y)) {
      return null;
    }
  }
  const reversed = ringSignedArea(points) < 0;
  const working = reversed ? points.slice().reverse() : points;
  const outside = external;
  const intersections = walkIntersections(working, x, y, radius);
  if (intersections.length === 0) {
    return null;
  }
  const selections = pairSelections(intersections, working.length);
  const pushed = sculptApplySelections(working, selections, outside, x, y, radius);
  if (pushed === null) {
    return null;
  }
  // The lead ruling after review pass 3, D1: each pushed point is
  // clamped to the extent before the spacing pass, so the points a push
  // past the image edge leaves collapsed on the edge are dropped here and
  // no two returned points sit under the spacing limit, and the pushed
  // ring never carries a point outside the picture, so the area label
  // measures the image for a freehand contour. The edge holds to the
  // float rounding of the client round trip, the lead ruling after
  // review pass 4, N2: the clamp runs in client px and the page maps the
  // ring back through its client to image transform, so a point clamped
  // onto the edge reads past it by float rounding, about 6e-6 image px
  // on the synthetic, review pass 4's B2 measurement, and not by a
  // clamp miss, the pass 5 ruling for N2.
  const clamped = pushed.map((point) => ({
    x: Math.min(Math.max(point.x, extent.minX), extent.maxX),
    y: Math.min(Math.max(point.y, extent.minY), extent.maxY),
  }));
  const spaced = dropBelowSpacing(clamped, minSpacing);
  // The lead ruling for review pass 3: a push whose result would keep
  // fewer than three points returns null, a stated departure, the
  // reference returning such a ring. A closed contour of fewer than
  // three points has no area and the page could not remeasure it, so
  // the push is refused, the ring is unchanged and no entry is
  // committed, the same outcome as the other null cases. The guard sits
  // after the drop because the drop is the last thing that can take the
  // count below three, the pushed ring arriving there with fewer than
  // three when the point guard removed a spike vertex and pushed no
  // samples.
  if (spaced.length < 3) {
    return null;
  }
  return reversed ? spaced.slice().reverse() : spaced;
}
