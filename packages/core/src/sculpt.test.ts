import { describe, expect, it } from "vitest";

import {
  dropBelowSpacing,
  eraseNearest,
  markNearGeometry,
  mipIndex,
  sculptApplySelections,
  sculptExternal,
  sculptPush,
  sculptVertex,
} from "./sculpt.js";
import type { MarkNearKind, SculptIntersection } from "./sculpt.js";

// The slice B ruling makes the side and the extent required arguments,
// the lead ruling after review pass 4, S1: every row passes the side
// sculptExternal gives for its press and this extent, whose bounds cover
// every fixture coordinate with room for every pushed sample, so the
// clamp the rule now always runs never moves a point and each row's
// pinned expectations are unchanged.
const UNBOUNDED = { minX: -1e6, minY: -1e6, maxX: 1e6, maxY: 1e6 };

// The press's own side, the answer sculptExternal gives for the row's
// press. The rows' presses are finite on rings of three or more points,
// so the refusal never fires, and the guard keeps the answer's null out
// of the required boolean.
const pressSide = (ring: readonly { x: number; y: number }[], x: number, y: number): boolean => {
  const answer = sculptExternal(ring, x, y);
  if (answer === null) {
    throw new Error("the row's press is not one sculptExternal answers");
  }
  return answer;
};

describe("sculpt, eraser and MIP index", () => {
  it("moves one vertex by the pixel delta", () => {
    const points = [
      { x: 0, y: 0 },
      { x: 1, y: 0 },
      { x: 0, y: 1 },
    ];
    // Vertex 1 starts at (1, 0). Adding (2, 3) gives (3, 3).
    expect(sculptVertex(points, 1, 0, 0, 2, 3)).toEqual([
      { x: 0, y: 0 },
      { x: 3, y: 3 },
      { x: 0, y: 1 },
    ]);
    expect(points[1]).toEqual({ x: 1, y: 0 });
  });

  it("refuses a short list and an index outside it", () => {
    expect(
      sculptVertex(
        [
          { x: 0, y: 0 },
          { x: 1, y: 0 },
        ],
        0,
        0,
        0,
        1,
        1,
      ),
    ).toBeNull();
    expect(
      sculptVertex(
        [
          { x: 0, y: 0 },
          { x: 1, y: 0 },
          { x: 0, y: 1 },
        ],
        3,
        0,
        0,
        1,
        1,
      ),
    ).toBeNull();
    expect(
      sculptVertex(
        [
          { x: Number.NaN, y: 0 },
          { x: 1, y: 0 },
          { x: 0, y: 1 },
        ],
        0,
        0,
        0,
        1,
        1,
      ),
    ).toBeNull();
  });

  it("names the nearer mark inside the radius", () => {
    const marks = [
      { id: "a", x: 0, y: 0 },
      { id: "b", x: 3, y: 4 },
    ];
    // Distance to a is 1. Distance to b is greater than 2.
    expect(eraseNearest(marks, 0, 1, 2)).toBe("a");
    expect(eraseNearest(marks, 3, 4, 1)).toBe("b");
  });

  it("keeps the earlier mark when the distances match", () => {
    expect(
      eraseNearest(
        [
          { id: "a", x: 0, y: 0 },
          { id: "b", x: 0, y: 0 },
        ],
        0,
        0,
        1,
      ),
    ).toBe("a");
    expect(eraseNearest([], 0, 0, 1)).toBeNull();
    expect(eraseNearest([{ id: "a", x: 0, y: 0 }], 5, 0, 1)).toBeNull();
    expect(eraseNearest([{ id: "a", x: 0, y: 0 }], 0, 0, 0)).toBeNull();
    expect(eraseNearest([{ id: "", x: 0, y: 0 }], 0, 0, 1)).toBeNull();
  });

  it("returns the earlier index of the maximum sample", () => {
    // The maximum is 5 at index 1 and index 2. The earlier index is 1.
    expect(mipIndex([1, 5, 5, 2])).toBe(1);
    expect(mipIndex([1, 3, 2])).toBe(1);
  });

  it("refuses an empty sample list and a non-finite sample", () => {
    expect(mipIndex([])).toBeNull();
    expect(mipIndex([1, Number.NaN])).toBeNull();
  });
});

describe("markNearGeometry, the eraser's per-kind near test", () => {
  it("measures a point distance for probe marks", () => {
    // PS3.3 C.18.6.1.2: POINT is one (column,row) pair. The probe's point
    // is (3, 4) and the click is (0, 0), so the distance is the 3-4-5
    // hypotenuse, 5, inside the eraser's 10 client px radius.
    const probe = [{ x: 3, y: 4 }];
    expect(markNearGeometry(probe, "probe", 0, 0, 10)).toBe(true);
    expect(markNearGeometry(probe, "probe", 0, 0, 4)).toBe(false);
    // The nearest of the mark's points decides.
    const two = [
      { x: 100, y: 100 },
      { x: 3, y: 4 },
    ];
    expect(markNearGeometry(two, "probe", 0, 0, 10)).toBe(true);
  });

  it("measures a text mark at its anchor or inside its label box", () => {
    // The page draws a text mark from its anchor at the baseline start
    // and measures the drawn label's bounding box, which it passes in
    // with the anchor: three points, the anchor first, then two
    // opposite corners of the box in client px. The anchor is (0, 0)
    // and the box runs from (2, -4) to (78, 18). Client px are y down,
    // so y = -4 is the box's top edge and y = 18 its bottom edge.
    const text = [
      { x: 0, y: 0 },
      { x: 2, y: -4 },
      { x: 78, y: 18 },
    ];
    // Inside the box is near whatever the radius.
    expect(markNearGeometry(text, "text", 40, 10, 1)).toBe(true);
    // The corner (2, -4) is on the box's edge and an equal distance is
    // near, as is the point (40, -4) on the top edge.
    expect(markNearGeometry(text, "text", 2, -4, 1)).toBe(true);
    expect(markNearGeometry(text, "text", 40, -4, 1)).toBe(true);
    // The click (78, 10) is on the right edge and the click (40, 18)
    // on the bottom edge, both outside the anchor radius,
    // hypot(78, 10) about 78.6 and hypot(40, 18) about 43.9, so an
    // exclusive edge comparison would refuse a click on the drawn box.
    // One px past either edge is outside the box and the radius.
    expect(markNearGeometry(text, "text", 78, 10, 1)).toBe(true);
    expect(markNearGeometry(text, "text", 40, 18, 1)).toBe(true);
    expect(markNearGeometry(text, "text", 79, 10, 1)).toBe(false);
    expect(markNearGeometry(text, "text", 40, 19, 1)).toBe(false);
    // Outside the box, and hypot(90, 10), about 90.55, from the anchor.
    expect(markNearGeometry(text, "text", 90, 10, 5)).toBe(false);
    // The anchor rule reaches outside the box: (0, -8) is 8 from the
    // anchor and above the box's top edge.
    expect(markNearGeometry(text, "text", 0, -8, 10)).toBe(true);
    expect(markNearGeometry(text, "text", 0, -20, 10)).toBe(false);
    // The click (0, -10) sits exactly at the radius, 10 from the
    // anchor and above the box's top edge, so an equal distance is
    // near and a strict comparison would refuse it.
    expect(markNearGeometry(text, "text", 0, -10, 10)).toBe(true);
    // A text mark without its box refuses.
    expect(markNearGeometry([{ x: 0, y: 0 }], "text", 0, 0, 10)).toBeNull();
    expect(
      markNearGeometry(
        [
          { x: 0, y: 0 },
          { x: 2, y: -4 },
        ],
        "text",
        0,
        0,
        10,
      ),
    ).toBeNull();
  });

  it("measures segment distances for length and arrow", () => {
    // PS3.3 C.18.6.1.2: POLYLINE connects consecutive pairs. The length
    // runs (0, 0) to (6, 8), 10 long. The click (3, 0) projects to the
    // foot (1.08, 1.44), so the distance is hypot(1.92, 1.44), which is
    // 2.4.
    const length = [
      { x: 0, y: 0 },
      { x: 6, y: 8 },
    ];
    expect(markNearGeometry(length, "length", 3, 0, 10)).toBe(true);
    expect(markNearGeometry(length, "length", 3, 0, 2)).toBe(false);
    // The click (3, 15) projects past the end, so the foot is the
    // endpoint (6, 8) and the distance is hypot(3, 7), about 7.62.
    expect(markNearGeometry(length, "length", 3, 15, 8)).toBe(true);
    expect(markNearGeometry(length, "length", 3, 15, 7)).toBe(false);
    // The plan's case list gives the arrow a segment distance, so the
    // near geometry is the shaft (0, 0) to (10, 0), not the head barbs.
    // The click (5, 8) is 8 from the shaft.
    const arrow = [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
    ];
    expect(markNearGeometry(arrow, "arrow", 5, 8, 10)).toBe(true);
    expect(markNearGeometry(arrow, "arrow", 5, 8, 7)).toBe(false);
  });

  it("measures the three drawn bracket segments of a height", () => {
    // The page draws a height as the three-segment bracket from the
    // start to the mid column at the start's row, up the mid column to
    // the end's row, then to the end, the page's height branch, so the
    // near geometry is those four drawn points as an open chain,
    // PS3.3 C.18.6.1.2 POLYLINE. The height (0, 0) to (100, 100) draws
    // the bracket (0, 0), (50, 0), (50, 100), (100, 100). The click
    // (25, 0) sits on the first leg, 0 away, and 25/sqrt(2), about
    // 17.68, from the undrawn diagonal, so a diagonal test would
    // refuse a click on the ink.
    const bracket = [
      { x: 0, y: 0 },
      { x: 50, y: 0 },
      { x: 50, y: 100 },
      { x: 100, y: 100 },
    ];
    expect(markNearGeometry(bracket, "height", 25, 0, 10)).toBe(true);
    // The click (25, 5) is 5 off the first leg and hypot(25, 5), about
    // 25.5, from the mid column.
    expect(markNearGeometry(bracket, "height", 25, 5, 5)).toBe(true);
    expect(markNearGeometry(bracket, "height", 25, 5, 4)).toBe(false);
    // The click (55, 50) is 5 off the mid column leg, the middle
    // segment, and hypot(5, 50), about 50.2, from the first and last
    // legs, so a rule that tested only the first and last segments
    // would refuse it.
    expect(markNearGeometry(bracket, "height", 55, 50, 5)).toBe(true);
    expect(markNearGeometry(bracket, "height", 55, 50, 4)).toBe(false);
    // The click (90, 100) sits on the last leg, 0 away, and 40 from
    // the mid column's end, so a rule that dropped the last leg would
    // refuse a click on the drawn ink. The click (90, 105) is 5 off
    // the last leg and hypot(40, 5), about 40.3, from the mid column.
    expect(markNearGeometry(bracket, "height", 90, 100, 10)).toBe(true);
    expect(markNearGeometry(bracket, "height", 90, 105, 5)).toBe(true);
    expect(markNearGeometry(bracket, "height", 90, 105, 4)).toBe(false);
    // The click (25, 25) sits on the undrawn diagonal, 25 from the
    // first leg and 25 from the mid column, and on no drawn ink.
    expect(markNearGeometry(bracket, "height", 25, 25, 10)).toBe(false);
    expect(markNearGeometry(bracket, "height", 25, 25, 25)).toBe(true);
    // A vertical height draws zero-length first and last legs, (0, 0),
    // (0, 0), (0, 12), (0, 12), and the click (5, 6) is 5 from the mid
    // column.
    const vertical = [
      { x: 0, y: 0 },
      { x: 0, y: 0 },
      { x: 0, y: 12 },
      { x: 0, y: 12 },
    ];
    expect(markNearGeometry(vertical, "height", 5, 6, 5)).toBe(true);
    expect(markNearGeometry(vertical, "height", 5, 6, 4)).toBe(false);
    // The two mark points without the bracket refuse.
    expect(
      markNearGeometry(
        [
          { x: 0, y: 0 },
          { x: 100, y: 100 },
        ],
        "height",
        25,
        0,
        10,
      ),
    ).toBeNull();
  });

  it("measures the two segments of an angle", () => {
    // The vertex is (4, 0) with arms to (0, 0) and (4, 3). The click
    // (6, 1) is hypot(2, 1), about 2.24, from the first arm's endpoint
    // and 2 from the second arm, so the near distance is 2.
    const angle = [
      { x: 0, y: 0 },
      { x: 4, y: 0 },
      { x: 4, y: 3 },
    ];
    expect(markNearGeometry(angle, "angle", 6, 1, 2)).toBe(true);
    expect(markNearGeometry(angle, "angle", 6, 1, 1)).toBe(false);
    // The click (0.8, 3.1) sits 2 from the undrawn closing side a
    // closed chain would add between (4, 3) and (0, 0), since
    // abs(3 x 0.8 - 4 x 3.1) / 5 = 2, while it is 3.1 from the first
    // arm and hypot(3.2, 0.1), about 3.2, from the second, so a closed
    // chain would erase a click on no ink.
    expect(markNearGeometry(angle, "angle", 0.8, 3.1, 3)).toBe(false);
    expect(markNearGeometry(angle, "angle", 0.8, 3.1, 4)).toBe(true);
  });

  it("measures the two axes of a bidirectional and the two Cobb segments", () => {
    // The two axes are two segments of two pairs each. Axis one runs
    // (0, 0) to (8, 0) and axis two (4, 10) to (4, 2). The click (12, 0)
    // is 4 past axis one's end and hypot(8, 2), about 8.25, from axis
    // two's end, so the near distance is 4.
    const bidirectional = [
      { x: 0, y: 0 },
      { x: 8, y: 0 },
      { x: 4, y: 10 },
      { x: 4, y: 2 },
    ];
    expect(markNearGeometry(bidirectional, "bidirectional", 12, 0, 5)).toBe(true);
    expect(markNearGeometry(bidirectional, "bidirectional", 12, 0, 3)).toBe(false);
    // The Cobb segments run (0, 0) to (10, 0) and (0, 6) to (10, 6). The
    // click (5, 9) is 9 from the first and 3 from the second, so only
    // the second segment puts it inside a radius of 3.
    const cobb = [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 0, y: 6 },
      { x: 10, y: 6 },
    ];
    expect(markNearGeometry(cobb, "cobb", 5, 9, 3)).toBe(true);
    expect(markNearGeometry(cobb, "cobb", 5, 9, 2)).toBe(false);
    // A second bidirectional, axes (0, 0) to (10, 0) and (5, -4) to
    // (5, 12). The click (9, -4) is 4 from the first axis, 4 from the
    // second and 4 from the endpoint (5, -4), and 16/sqrt(41), about
    // 2.5, from the undrawn connector a chain would draw from (10, 0)
    // to (5, -4), so a chain test would erase a click 4 px from the
    // ink at a radius of 3.
    const crossed = [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 5, y: -4 },
      { x: 5, y: 12 },
    ];
    expect(markNearGeometry(crossed, "bidirectional", 9, -4, 3)).toBe(false);
    expect(markNearGeometry(crossed, "bidirectional", 9, -4, 4)).toBe(true);
    // The click (5, 3) between the two Cobb segments is 3 from each
    // and sits on the undrawn connector a chain would draw from (10, 0)
    // to (0, 6), so a chain test would erase it at any radius.
    expect(markNearGeometry(cobb, "cobb", 5, 3, 2)).toBe(false);
    expect(markNearGeometry(cobb, "cobb", 5, 3, 4)).toBe(true);
  });

  it("measures the four edges of a rect", () => {
    // The corners are (0, 0), (10, 0), (10, 6) and (0, 6). The click
    // (15, 3) is 5 from the right edge. The click (5, -4) is 4 from the
    // top edge, client px are y down, but hypot(5, 4), about 6.4, from
    // the first corner, so a representative-point test would miss it.
    // The click (5, 9) is 3 from the bottom edge.
    const rect = [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 10, y: 6 },
      { x: 0, y: 6 },
    ];
    expect(markNearGeometry(rect, "rect", 15, 3, 5)).toBe(true);
    expect(markNearGeometry(rect, "rect", 15, 3, 4)).toBe(false);
    expect(markNearGeometry(rect, "rect", 5, -4, 4)).toBe(true);
    expect(markNearGeometry(rect, "rect", 5, -4, 3)).toBe(false);
    expect(markNearGeometry(rect, "rect", 5, 9, 3)).toBe(true);
    expect(markNearGeometry(rect, "rect", 5, 9, 2)).toBe(false);
    // The click (-4, 3) is 4 from the left edge, the closing edge back
    // to (0, 0), and 5 from either end of it.
    expect(markNearGeometry(rect, "rect", -4, 3, 4)).toBe(true);
    expect(markNearGeometry(rect, "rect", -4, 3, 3)).toBe(false);
    // The click (5, 3) sits inside, 3 from the nearest edge.
    expect(markNearGeometry(rect, "rect", 5, 3, 3)).toBe(true);
    expect(markNearGeometry(rect, "rect", 5, 3, 2)).toBe(false);
  });

  it("measures a rect at a non-quadrant rotation whose corners are mapped by hand", () => {
    // The plan's fixture row asks for this case. The image-space corners
    // (0, 0), (20, 0), (20, 10) and (0, 10) are rotated by 30 degrees,
    // the way the page's imageToClient maps them before the near test,
    // with cos 30 = 0.8660254037844387: (0, 0), (17.32050807568877, 10),
    // (12.32050807568877, 18.660254037844386) and (-5, 8.660254037844386).
    // The click sits 8 client px outward from the first edge's midpoint
    // (8.660254037844386, 5) along that edge's outward unit normal
    // (0.5, -0.8660254037844387), so its distance to the rect is 8.
    const rotated = [
      { x: 0, y: 0 },
      { x: 17.32050807568877, y: 10 },
      { x: 12.32050807568877, y: 18.660254037844386 },
      { x: -5, y: 8.660254037844386 },
    ];
    const clickX = 8.660254037844386 + 8 * 0.5;
    const clickY = 5 - 8 * 0.8660254037844387;
    expect(markNearGeometry(rotated, "rect", clickX, clickY, 10)).toBe(true);
    expect(markNearGeometry(rotated, "rect", clickX, clickY, 7)).toBe(false);
  });

  it("measures the drawn polygon path for contour, spline and livewire", () => {
    // The plan's near geometry for these kinds is the drawn polygon
    // path, so the path closes back to the first point. The square
    // (0, 0), (10, 0), (10, 10), (0, 10) has its closing edge on x = 0.
    // The click (-6, 5) is 6 from that closing edge and hypot(6, 5),
    // about 7.81, from the open chain's nearest end, so a radius of 7
    // tells the two apart.
    const square = [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 10, y: 10 },
      { x: 0, y: 10 },
    ];
    expect(markNearGeometry(square, "contour", -6, 5, 7)).toBe(true);
    expect(markNearGeometry(square, "contour", -6, 5, 5)).toBe(false);
    // The click (5, -6) is 6 from the top edge, client px are y down.
    expect(markNearGeometry(square, "contour", 5, -6, 6)).toBe(true);
    expect(markNearGeometry(square, "contour", 5, -6, 5)).toBe(false);
    // The spline's near geometry is the polygon path of its points.
    expect(markNearGeometry(square, "spline", -6, 5, 7)).toBe(true);
    expect(markNearGeometry(square, "spline", -6, 5, 5)).toBe(false);
    // The livewire's right edge is 10 from the click (20, 5).
    expect(markNearGeometry(square, "livewire", 20, 5, 10)).toBe(true);
    expect(markNearGeometry(square, "livewire", 20, 5, 9)).toBe(false);
  });

  it("measures a circle by its drawn semi-axes", () => {
    // The circle takes the ellipse rule with its drawn semi-axes in
    // client px, because the page draws a circle as an SVG ellipse and
    // an index-space circle under a display aspect is a client
    // ellipse. The input is four points, the first pair the endpoints
    // of one drawn axis and the second the endpoints of the other, in
    // either order. A client circle of radius 50 centred at the origin:
    const circle = [
      { x: -50, y: 0 },
      { x: 50, y: 0 },
      { x: 0, y: -50 },
      { x: 0, y: 50 },
    ];
    expect(markNearGeometry(circle, "circle", 58, 0, 10)).toBe(true);
    expect(markNearGeometry(circle, "circle", 62, 0, 10)).toBe(false);
    expect(markNearGeometry(circle, "circle", 0, 0, 10)).toBe(false);
    // The click (0, -57) is 7 from the outline at (0, -50).
    expect(markNearGeometry(circle, "circle", 0, -57, 10)).toBe(true);
    // An equal distance is near, as in eraseNearest.
    expect(markNearGeometry(circle, "circle", 60, 0, 10)).toBe(true);
    // A circle drawn on a 1:2 aspect is 40 by 80 client px. The click
    // (0, 84) is 4 from the drawn outline at (0, 80) and the click
    // (44, 0) is 4 from it at (40, 0).
    const drawn = [
      { x: -40, y: 0 },
      { x: 40, y: 0 },
      { x: 0, y: -80 },
      { x: 0, y: 80 },
    ];
    expect(markNearGeometry(drawn, "circle", 0, 84, 4)).toBe(true);
    expect(markNearGeometry(drawn, "circle", 0, 84, 3)).toBe(false);
    expect(markNearGeometry(drawn, "circle", 44, 0, 4)).toBe(true);
    expect(markNearGeometry(drawn, "circle", 44, 0, 3)).toBe(false);
    // The click (0, 44) is 36 from the drawn outline at (0, 80). A rule
    // that read the drawn mark as a client circle of radius 40 would
    // call it 4 away and erase it.
    expect(markNearGeometry(drawn, "circle", 0, 44, 10)).toBe(false);
    // The click (20, 30) sits inside the drawn outline, 16.6928 from
    // the nearest drawn point, sampled from the outline at 20,000,000
    // parameter steps with a local refinement. The frame reads the
    // longer drawn axis as the major one, so a rule that kept the
    // first pair as the major would bisect to the far side of the
    // curve and refuse the click.
    expect(markNearGeometry(drawn, "circle", 20, 30, 17)).toBe(true);
    expect(markNearGeometry(drawn, "circle", 20, 30, 16)).toBe(false);
    // A drawn axis of zero length refuses.
    expect(
      markNearGeometry(
        [
          { x: 0, y: 0 },
          { x: 0, y: 0 },
          { x: 0, y: -80 },
          { x: 0, y: 80 },
        ],
        "circle",
        10,
        10,
        10,
      ),
    ).toBeNull();
  });

  it("measures an ETDRS grid by its drawn rings, spokes and centre", () => {
    // The page draws the grid as the polylines of the note's marks, so
    // the near test takes the centre point plus those drawn chains in
    // an extra chains argument, each chain the open polyline given,
    // rings already closed. Near is within the eraser radius of any
    // drawn ring or spoke, or within 10 px of the centre, the
    // reference's rule. The centre is (0, 0), the inner ring the
    // diamond (30, 0), (0, 30), (-30, 0), (0, -30) closed back to
    // (30, 0), and one spoke the 45 degree segment from (21.2132,
    // 21.2132), the rim of a radius 30 ring, to (42.4264, 42.4264).
    const centre = [{ x: 0, y: 0 }];
    const chains = [
      [
        { x: 30, y: 0 },
        { x: 0, y: 30 },
        { x: -30, y: 0 },
        { x: 0, y: -30 },
        { x: 30, y: 0 },
      ],
      [
        { x: 15 * Math.SQRT2, y: 15 * Math.SQRT2 },
        { x: 30 * Math.SQRT2, y: 30 * Math.SQRT2 },
      ],
    ];
    // The click (0, 34) is 4 from the ring at the vertex (0, 30) and
    // hypot(21.2132, 12.7868), about 24.77, from the spoke's near end.
    expect(markNearGeometry(centre, "etdrs", 0, 34, 4, chains)).toBe(true);
    expect(markNearGeometry(centre, "etdrs", 0, 34, 3, chains)).toBe(false);
    // The click (31, 29) is sqrt(2), about 1.4142, from the spoke, its
    // foot on the spoke's line x = y at (30, 30), and 30/sqrt(2),
    // about 21.21, from the ring along the line x + y = 30.
    expect(markNearGeometry(centre, "etdrs", 31, 29, 2, chains)).toBe(true);
    expect(markNearGeometry(centre, "etdrs", 31, 29, 1, chains)).toBe(false);
    // The centre rule is a fixed 10 px, not the eraser radius: (0, 9)
    // and the boundary (0, 10) are near at a radius of 1, while (0, 11)
    // is 19/sqrt(2), about 13.44, from the ring and about 23.54 from
    // the spoke and not near at a radius of 5.
    expect(markNearGeometry(centre, "etdrs", 0, 9, 1, chains)).toBe(true);
    expect(markNearGeometry(centre, "etdrs", 0, 10, 1, chains)).toBe(true);
    expect(markNearGeometry(centre, "etdrs", 0, 11, 5, chains)).toBe(false);
    // A grid without its drawn chains refuses, as does a chain with a
    // single point, and chains on a kind that takes none.
    expect(markNearGeometry(centre, "etdrs", 0, 34, 4)).toBeNull();
    expect(markNearGeometry(centre, "etdrs", 0, 34, 4, [])).toBeNull();
    expect(markNearGeometry(centre, "etdrs", 0, 34, 4, [[{ x: 30, y: 0 }]])).toBeNull();
    expect(markNearGeometry([{ x: 3, y: 4 }], "probe", 0, 0, 10, chains)).toBeNull();
    // The old centre-and-rim pair shape refuses.
    expect(
      markNearGeometry(
        [
          { x: 0, y: 0 },
          { x: 50, y: 0 },
        ],
        "etdrs",
        0,
        0,
        10,
      ),
    ).toBeNull();
  });

  it("measures the shortest distance to an ellipse's outline", () => {
    // PS3.3 C.18.6.1.2: ELLIPSE is four pairs, the major axis endpoints
    // then the minor, the reading sr.ts already encodes. The near
    // distance is the shortest distance from the click to the outline,
    // the closest point on the curve, in the ellipse's own rotated
    // frame. The major (20, 20) to (20, 60) gives the centre (20, 40)
    // and semi-axis 20, the minor (10, 40) to (30, 40) gives
    // semi-axis 10, and the evolute limit (a^2 - b^2) / a is 15.
    const ellipse = [
      { x: 20, y: 20 },
      { x: 20, y: 60 },
      { x: 10, y: 40 },
      { x: 30, y: 40 },
    ];
    // The click (20, 65) is on the major axis, 25 from the centre and
    // past the evolute limit, so the nearest outline point is the
    // vertex and the distance is 5.
    expect(markNearGeometry(ellipse, "ellipse", 20, 65, 10)).toBe(true);
    // The click (20, 80) is 40 along the major axis, so the vertex is
    // 20 away, outside a radius of 10.
    expect(markNearGeometry(ellipse, "ellipse", 20, 80, 10)).toBe(false);
    // The click (35, 40) is on the minor axis, 15 from the centre, and
    // the nearest outline point is the minor vertex, so 5.
    expect(markNearGeometry(ellipse, "ellipse", 35, 40, 10)).toBe(true);
    expect(markNearGeometry(ellipse, "ellipse", 35, 40, 4)).toBe(false);
    // From the centre the nearest outline point is a minor vertex, 10
    // away, and an equal distance is near.
    expect(markNearGeometry(ellipse, "ellipse", 20, 40, 10)).toBe(true);
    // A second ellipse, major (100, 0) to (140, 0) and minor (120, -8)
    // to (120, 8), centre (120, 0), semi-axes 20 and 8, evolute limit
    // (20^2 - 8^2) / 20 = 16.8.
    const wide = [
      { x: 100, y: 0 },
      { x: 140, y: 0 },
      { x: 120, y: -8 },
      { x: 120, y: 8 },
    ];
    // The click (145, 0) is 25 along the major axis, past the evolute
    // limit, so the nearest outline point is the vertex and the
    // distance is 5.
    expect(markNearGeometry(wide, "ellipse", 145, 0, 10)).toBe(true);
    // The click (155, 0) is 35 along the major axis, so the vertex is
    // 15 away, outside a radius of 10.
    expect(markNearGeometry(wide, "ellipse", 155, 0, 10)).toBe(false);
    // The click (120, 11) is on the minor axis, so the minor vertex is
    // 3 away.
    expect(markNearGeometry(wide, "ellipse", 120, 11, 10)).toBe(true);
    // The click (126, 0) sits 6 along the major axis, inside the
    // evolute limit 16.8, so the nearest outline point is the normal
    // foot off the axis, at cos t = 6 x 20 / (20^2 - 8^2) = 5/14, the
    // point (50/7, 12 sqrt(19) / 7), about (7.1429, 7.4724), and the
    // distance is sqrt(2800) / 7 = 20 / sqrt(7), about 7.5593, not the
    // 14 the ray from the centre through the click measures.
    expect(markNearGeometry(wide, "ellipse", 126, 0, 8)).toBe(true);
    expect(markNearGeometry(wide, "ellipse", 126, 0, 7)).toBe(false);
    // The click (150, 12) is 14.5345 from the outline, sampled from
    // the curve at 20,000,000 parameter steps with a local refinement,
    // not the 17.08 the ray measures.
    expect(markNearGeometry(wide, "ellipse", 150, 12, 10)).toBe(false);
    expect(markNearGeometry(wide, "ellipse", 150, 12, 15)).toBe(true);
    expect(markNearGeometry(wide, "ellipse", 150, 12, 14)).toBe(false);
    // The click (134, 8) is 2.1427 from the outline by the same
    // sampling, not the 2.91 ray value, and an equal distance is near.
    expect(markNearGeometry(wide, "ellipse", 134, 8, 10)).toBe(true);
    expect(markNearGeometry(wide, "ellipse", 134, 8, 3)).toBe(true);
    expect(markNearGeometry(wide, "ellipse", 134, 8, 2)).toBe(false);
    // A third ellipse with integer endpoints, the review's D1 row,
    // PS3.3 C.18.6.1.2 ELLIPSE. The major (0, 0) to (40, 30) gives the
    // centre (20, 15), semi-axis 25 on the 3-4-5 direction (4/5, 3/5),
    // and the minor (14, 23) to (26, 7) gives semi-axis 10. The
    // evolute limit is (25^2 - 10^2) / 25 = 21. The click (8, 6) is 15
    // along the major axis from the centre, inside the limit, so the
    // nearest outline point is the off-axis normal foot at
    // cos t = 15 x 25 / 525 = 5/7, and the distance is
    // hypot(15 - 125/7, 10 x sqrt(24/49)) = 20 / sqrt(7), about
    // 7.5593. The frame rotation's rounding leaves the click a residue
    // off the axis, the near-exact case the bisection loses.
    const tilted = [
      { x: 0, y: 0 },
      { x: 40, y: 30 },
      { x: 14, y: 23 },
      { x: 26, y: 7 },
    ];
    expect(markNearGeometry(tilted, "ellipse", 8, 6, 10)).toBe(true);
    expect(markNearGeometry(tilted, "ellipse", 8, 6, 7.5594)).toBe(true);
    expect(markNearGeometry(tilted, "ellipse", 8, 6, 7.5592)).toBe(false);
  });

  it("takes the on-axis form for a click a stated residue off the major axis", () => {
    // An axis-aligned ellipse with semi-axes a and b and a click on the
    // major axis at x inside the evolute limit (a^2 - b^2) / a has its
    // nearest outline point at the off-axis normal foot, at distance
    // b sqrt(1 - x^2 / (a^2 - b^2)). The residues below sit under the
    // on-axis threshold b^2 x 65536 x Number.EPSILON (1.455e-9 at b = 10,
    // 2.33e-6 at b = 400) and above the thresholds b^2 x Number.EPSILON
    // and b^2 x 256 x Number.EPSILON and the absolute 1e-9, so a smaller
    // or absolute threshold sends them into the bisection.
    // a = 25, b = 10, x = 15: limit 21, distance 10 sqrt(300 / 525) =
    // 20 / sqrt(7), about 7.559289.
    const wide = [
      { x: -25, y: 0 },
      { x: 25, y: 0 },
      { x: 0, y: -10 },
      { x: 0, y: 10 },
    ];
    for (const residue of [1e-13, 1e-11]) {
      expect(markNearGeometry(wide, "ellipse", 15, residue, 7.5594)).toBe(true);
      expect(markNearGeometry(wide, "ellipse", 15, residue, 7.5592)).toBe(false);
    }
    // a = 1000, b = 400, x = 500: limit 840, distance
    // 400 sqrt(1 - 250000 / 840000), about 335.232684.
    const large = [
      { x: -1000, y: 0 },
      { x: 1000, y: 0 },
      { x: 0, y: -400 },
      { x: 0, y: 400 },
    ];
    expect(markNearGeometry(large, "ellipse", 500, 1e-8, 335.2328)).toBe(true);
    expect(markNearGeometry(large, "ellipse", 500, 1e-8, 335.2326)).toBe(false);
  });

  it("measures the true distance to an eccentric ellipse's outline", () => {
    // The review's counter-example, semi-axes 100 and 20 centred at
    // the origin. The refused ray rule measures 10.19 for the first
    // click, hypot(40, 14) x (1 - s) / s at s = hypot(0.4, 0.7), while
    // the true distance to the outline is 4.3137, inside the eraser
    // radius. Both true distances are sampled from the outline at
    // 20,000,000 parameter steps with a local ternary refinement, not
    // taken from the function under test.
    const eccentric = [
      { x: -100, y: 0 },
      { x: 100, y: 0 },
      { x: 0, y: -20 },
      { x: 0, y: 20 },
    ];
    // The click (40, 14) samples to 4.3137156, and the tight radii
    // straddle it to four decimals.
    expect(markNearGeometry(eccentric, "ellipse", 40, 14, 4.3138)).toBe(true);
    expect(markNearGeometry(eccentric, "ellipse", 40, 14, 4.3137)).toBe(false);
    expect(markNearGeometry(eccentric, "ellipse", 40, 14, 5)).toBe(true);
    expect(markNearGeometry(eccentric, "ellipse", 40, 14, 4)).toBe(false);
    // The click (60, 10) samples to 5.9320748.
    expect(markNearGeometry(eccentric, "ellipse", 60, 10, 6)).toBe(true);
    expect(markNearGeometry(eccentric, "ellipse", 60, 10, 5)).toBe(false);
  });

  it("measures a rotated ellipse in its own frame", () => {
    // The F-283 ellipse can rotate by a non-quadrant angle, so the
    // frame must rotate the click by the ellipse's own angle. The
    // semi-axes 20 and 8 rotated by 30 degrees, cos 30 =
    // 0.8660254037844387: the major endpoints are plus and minus
    // (17.320508075688774, 10) and the minor plus and minus
    // (-4, 6.928203230275509). The evolute limit is 16.8 as before.
    const cosine = Math.cos(Math.PI / 6);
    const sine = Math.sin(Math.PI / 6);
    const rotated = [
      { x: -20 * cosine, y: -20 * sine },
      { x: 20 * cosine, y: 20 * sine },
      { x: 8 * sine, y: -8 * cosine },
      { x: -8 * sine, y: 8 * cosine },
    ];
    // The click (26 cos 30, 26 sin 30) is on the rotated major axis 26
    // from the centre, past the evolute limit, so the vertex is 6
    // away, confirmed by sampling the outline, 6.0000000. A frame
    // rotated the wrong way would rotate the click by +30 degrees
    // instead and read the point (13, 22.5167), 15.8671 from the
    // outline, and refuse the click at a radius of 6.
    expect(markNearGeometry(rotated, "ellipse", 26 * cosine, 26 * sine, 6)).toBe(true);
    expect(markNearGeometry(rotated, "ellipse", 26 * cosine, 26 * sine, 5)).toBe(false);
    // The click (15 cos 30, 15 sin 30) is on the rotated major axis 15
    // from the centre, inside the evolute limit, so the nearest
    // outline point is the off-axis normal foot at
    // cos t = 15 x 20 / 336 = 25/28, and the distance is
    // sqrt(1036) / 7, about 4.598136, confirmed by sampling. The radii
    // straddle the worked value on the 1e-4 grid, so a wrong distance like the
    // 4.9156 the bisection returned before the axis snap cannot pass.
    expect(markNearGeometry(rotated, "ellipse", 15 * cosine, 15 * sine, 4.5982)).toBe(true);
    expect(markNearGeometry(rotated, "ellipse", 15 * cosine, 15 * sine, 4.5980)).toBe(false);
  });

  it("refuses non-finite input, a non-positive radius and an unknown shape", () => {
    const length = [
      { x: 0, y: 0 },
      { x: 6, y: 8 },
    ];
    expect(markNearGeometry(length, "length", Number.NaN, 0, 10)).toBeNull();
    expect(markNearGeometry(length, "length", 0, Number.NaN, 10)).toBeNull();
    expect(markNearGeometry(length, "length", 0, 0, 0)).toBeNull();
    expect(markNearGeometry(length, "length", 0, 0, -1)).toBeNull();
    expect(markNearGeometry(length, "length", 0, 0, Number.POSITIVE_INFINITY)).toBeNull();
    expect(
      markNearGeometry(
        [
          { x: Number.NaN, y: 0 },
          { x: 6, y: 8 },
        ],
        "length",
        0,
        0,
        10,
      ),
    ).toBeNull();
    expect(markNearGeometry([], "probe", 0, 0, 10)).toBeNull();
    // A kind the plan's case list does not name refuses.
    expect(markNearGeometry(length, "waveform" as MarkNearKind, 0, 0, 10)).toBeNull();
    // Each shape keeps its own point count, PS3.3 C.18.6.1.2.
    expect(markNearGeometry([{ x: 0, y: 0 }], "length", 0, 0, 10)).toBeNull();
    expect(markNearGeometry([{ x: 0, y: 0 }], "contour", 0, 0, 10)).toBeNull();
    expect(
      markNearGeometry(
        [
          { x: 0, y: 0 },
          { x: 4, y: 0 },
        ],
        "angle",
        0,
        0,
        10,
      ),
    ).toBeNull();
    expect(
      markNearGeometry([{ x: 0, y: 0 }], "circle", 0, 0, 10),
    ).toBeNull();
    expect(
      markNearGeometry(
        [
          { x: 0, y: 0 },
          { x: 50, y: 0 },
          { x: 0, y: 50 },
        ],
        "ellipse",
        0,
        0,
        10,
      ),
    ).toBeNull();
    expect(
      markNearGeometry(
        [
          { x: 0, y: 0 },
          { x: 10, y: 0 },
          { x: 10, y: 6 },
        ],
        "rect",
        0,
        0,
        10,
      ),
    ).toBeNull();
    expect(
      markNearGeometry(
        [
          { x: 0, y: 0 },
          { x: 10, y: 0 },
          { x: 0, y: 6 },
        ],
        "bidirectional",
        0,
        0,
        10,
      ),
    ).toBeNull();
    // A circle with a zero drawn axis and an ellipse of zero major
    // axis refuse.
    expect(
      markNearGeometry(
        [
          { x: 0, y: 0 },
          { x: 0, y: 0 },
          { x: 0, y: -80 },
          { x: 0, y: 80 },
        ],
        "circle",
        10,
        10,
        10,
      ),
    ).toBeNull();
    expect(
      markNearGeometry(
        [
          { x: 0, y: 0 },
          { x: 0, y: 0 },
          { x: 0, y: 10 },
          { x: 0, y: -10 },
        ],
        "ellipse",
        5,
        0,
        10,
      ),
    ).toBeNull();
  });
});

describe("sculptor push, F-284 slice A2b", () => {
  // The push runs in client CSS px on a closed ring. The page maps the
  // mark through imageToClient before calling, so every fixture below is
  // a client space input and the function converts nothing. The expected
  // rings are the plan's Tests fixture row, hand computed under the rule
  // Scope 2 states, which ports the reference walk in SculptorTool.js
  // 126-233, 235-271 and 376-386 with the edge angles of
  // CircleSculptCursor.js 50-57. The sculptor push is a UI interaction
  // rule, there is no PS3.3 object behind it, so the row and the
  // reference lines are the cited source for every expected value, the
  // way the row itself cites them.

  // The row prints its samples to four decimals, so the comparison
  // tolerance is 1e-4 on every coordinate.
  function expectRing(
    actual: readonly { x: number; y: number }[] | null,
    expected: readonly (readonly [number, number])[],
  ): void {
    expect(actual).not.toBeNull();
    if (actual === null) {
      return;
    }
    expect(actual).toHaveLength(expected.length);
    for (let i = 0; i < expected.length; i += 1) {
      const point = actual[i];
      const want = expected[i];
      if (point === undefined || want === undefined) {
        continue;
      }
      expect(Math.abs(point.x - want[0])).toBeLessThanOrEqual(1e-4);
      expect(Math.abs(point.y - want[1])).toBeLessThanOrEqual(1e-4);
    }
  }

  const externalRing = [
    { x: -20, y: 5 },
    { x: 0, y: 5 },
    { x: 20, y: 5 },
    { x: 20, y: 30 },
    { x: -20, y: 30 },
  ];

  it("pushes an external press on a clockwise ring to the circle's edge", () => {
    // The row's first case. Ring (-20, 5), (0, 5), (20, 5), (20, 30),
    // (-20, 30), signed area +1000, circle centre (0, 0) and radius 10
    // client px, the cursor outside the contour. The crossing segments'
    // midpoints (-10, 5) and (10, 5) give a0 = atan2(5, -10) =
    // 2.677945 rad and ae = atan2(5, 10) = 0.463648 rad, external and
    // closed takes aeAlt, count = ceil(2.214297 / 0.25) = 9 and the
    // step is -0.246033 rad. (0, 5) is removed and no pair is dropped.
    // The row's second sample (-7.5857, 6.5159) is the divided step,
    // not the fixed 0.25 rad step whose second sample the row gives as
    // (-7.5598, 6.5460), so the asserted sample pins the division.
    const pushed = sculptPush(externalRing, 0, 0, 10, 1, pressSide(externalRing, 0, 0), UNBOUNDED);
    expectRing(pushed, [
      [20, 5],
      [20, 30],
      [-20, 30],
      [-20, 5],
      [-8.9443, 4.4721],
      [-7.5857, 6.5159],
      [-5.7703, 8.1673],
      [-3.6073, 9.3267],
      [-1.2271, 9.9244],
      [1.2271, 9.9244],
      [3.6073, 9.3267],
      [5.7703, 8.1673],
      [7.5857, 6.5159],
      [8.9443, 4.4721],
    ]);
    expect(externalRing[1]).toEqual({ x: 0, y: 5 });
  });

  it("normalises a counter-clockwise ring before the walk and reverses back", () => {
    // The row's second case. The same ring reversed, (-20, 30), (20, 30),
    // (20, 5), (0, 5), (-20, 5), signed area -1000. Normalised clockwise
    // before the walk, its result is the same ten samples in reverse
    // order ahead of the same four kept corners. Without the
    // normalisation the walk would take aeAlt = -3.605240 and count 17,
    // over the cursor's far side. The row pins the samples and the
    // corner set, the corner run's order is the working copy's run
    // reversed back, (20, 5), (20, 30), (-20, 30), (-20, 5) read
    // backwards.
    const reversed = [
      { x: -20, y: 30 },
      { x: 20, y: 30 },
      { x: 20, y: 5 },
      { x: 0, y: 5 },
      { x: -20, y: 5 },
    ];
    const pushed = sculptPush(reversed, 0, 0, 10, 1, pressSide(reversed, 0, 0), UNBOUNDED);
    expectRing(pushed, [
      [8.9443, 4.4721],
      [7.5857, 6.5159],
      [5.7703, 8.1673],
      [3.6073, 9.3267],
      [1.2271, 9.9244],
      [-1.2271, 9.9244],
      [-3.6073, 9.3267],
      [-5.7703, 8.1673],
      [-7.5857, 6.5159],
      [-8.9443, 4.4721],
      [-20, 5],
      [-20, 30],
      [20, 30],
      [20, 5],
    ]);
  });

  it("pushes an internal press outward on the increasing arc", () => {
    // The row's third case. Ring (20, 5), (0, 5), (-20, 5), (-20, -30),
    // (20, -30), signed area +1400, centre (0, 0) inside the ring, so
    // the press is internal, the side sculptExternal gives for this
    // press, the containment read the reference takes per move
    // (SculptorTool.js 376-386) and the press fixes once, and ae stays
    // the increasing arc, a0 = 0.463648 to ae = 2.677945,
    // count 9. The ten samples run outside the region.
    const ring = [
      { x: 20, y: 5 },
      { x: 0, y: 5 },
      { x: -20, y: 5 },
      { x: -20, y: -30 },
      { x: 20, y: -30 },
    ];
    const pushed = sculptPush(ring, 0, 0, 10, 1, pressSide(ring, 0, 0), UNBOUNDED);
    expectRing(pushed, [
      [-20, 5],
      [-20, -30],
      [20, -30],
      [20, 5],
      [8.9443, 4.4721],
      [7.5857, 6.5159],
      [5.7703, 8.1673],
      [3.6073, 9.3267],
      [1.2271, 9.9244],
      [-1.2271, 9.9244],
      [-3.6073, 9.3267],
      [-5.7703, 8.1673],
      [-7.5857, 6.5159],
      [-8.9443, 4.4721],
    ]);
  });

  it("pairs four crossings by angle and merges them into one selection", () => {
    // The row's fourth case. Ring (-30, -30), (30, -30), (8, 0),
    // (30, 30), (-30, 30), (-8, 0), signed area +2280, circle centre
    // (0, 0) and radius 15, press inside. The crossing midpoints
    // (19, -15), (19, 15), (-19, 15) and (-19, -15) sit at angles
    // -0.668289, 0.668289, 2.473303 and -2.473303, findNext pairs them
    // into two selections and the sort and merge join them into one.
    // All four corners are kept, the neck vertices (8, 0) and (-8, 0)
    // are replaced by a right arc from 5.614896 to 6.951475 and a left
    // arc from 2.473303 to 3.809882, count 6 each, through (15, 0) and
    // (-15, 0), 18 points.
    const ring = [
      { x: -30, y: -30 },
      { x: 30, y: -30 },
      { x: 8, y: 0 },
      { x: 30, y: 30 },
      { x: -30, y: 30 },
      { x: -8, y: 0 },
    ];
    const pushed = sculptPush(ring, 0, 0, 15, 1, pressSide(ring, 0, 0), UNBOUNDED);
    expect(pushed).not.toBeNull();
    if (pushed === null) {
      return;
    }
    expect(pushed).toHaveLength(18);
    // The corners keep their places, 0 to 1 before the right arc, 9 to
    // 10 between the arcs, and the neck vertices are gone.
    expectRing(pushed.slice(0, 2), [
      [-30, -30],
      [30, -30],
    ]);
    expectRing(pushed.slice(9, 11), [
      [30, 30],
      [-30, 30],
    ]);
    for (const point of pushed) {
      expect(point.x === 8 && point.y === 0).toBe(false);
      expect(point.x === -8 && point.y === 0).toBe(false);
    }
    // Every arc sample sits on the cursor circle, radius 15 from the
    // row's centre. The right arc is samples 2 to 8, seven samples for
    // count 6, from the row's 5.614896 through (15, 0) to 6.951475.
    for (let i = 2; i <= 8; i += 1) {
      const point = pushed[i];
      if (point !== undefined) {
        expect(Math.hypot(point.x, point.y)).toBeLessThanOrEqual(15 + 1e-4);
        expect(Math.hypot(point.x, point.y)).toBeGreaterThanOrEqual(15 - 1e-4);
      }
    }
    if (pushed[2] !== undefined && pushed[5] !== undefined && pushed[8] !== undefined) {
      expect(Math.abs(Math.atan2(pushed[2].y, pushed[2].x) - -0.668289)).toBeLessThanOrEqual(1e-4);
      expectRing(pushed.slice(5, 6), [[15, 0]]);
      expect(Math.abs(Math.atan2(pushed[8].y, pushed[8].x) - 0.668289)).toBeLessThanOrEqual(1e-4);
    }
    // The left arc is samples 11 to 17, from the row's 2.473303 through
    // (-15, 0) to 3.809882, whose atan2 is -2.473303.
    for (let i = 11; i <= 17; i += 1) {
      const point = pushed[i];
      if (point !== undefined) {
        expect(Math.hypot(point.x, point.y)).toBeLessThanOrEqual(15 + 1e-4);
        expect(Math.hypot(point.x, point.y)).toBeGreaterThanOrEqual(15 - 1e-4);
      }
    }
    if (pushed[11] !== undefined && pushed[14] !== undefined && pushed[17] !== undefined) {
      expect(Math.abs(Math.atan2(pushed[11].y, pushed[11].x) - 2.473303)).toBeLessThanOrEqual(1e-4);
      expectRing(pushed.slice(14, 15), [[-15, 0]]);
      expect(Math.abs(Math.atan2(pushed[17].y, pushed[17].x) - -2.473303)).toBeLessThanOrEqual(1e-4);
    }
  });

  it("records a wrap crossing with the reference's unwrapped index", () => {
    // The row's fourth ring rotated to start at (8, 0), so the wrap
    // crossing, the transition from the last vertex (30, -30) to the
    // first (8, 0), is an entry. The reference records a crossing's
    // index as the unwrapped walk index, length at the wrap
    // (SculptorTool.js 204), and the selection sort
    // (SculptorTool.js 257) and the merge test
    // (SculptorTool.js 277) read that raw index, so a wrap entry must
    // sort last for the two selections to merge in the reference's
    // walk order. An index taken modulo the ring's length sorts the
    // wrap entry first, the merged selection then starts its walk at
    // the wrap's pushRange and the ring comes back in a different
    // drawn order, so this rotation pins the reference's form.
    const rotated = [
      { x: 8, y: 0 },
      { x: 30, y: 30 },
      { x: -30, y: 30 },
      { x: -8, y: 0 },
      { x: -30, y: -30 },
      { x: 30, y: -30 },
    ];
    // The row's fourth case's 18 points in the order the reference
    // produces for this rotation, derived from the row's own numbers:
    // with the wrap entry sorted last the merge joins the selections
    // into one walk that starts at the first selection's exit's
    // relIndex 7, so the pushRange from 7 to the entry at 3 first
    // keeps the corners (30, 30) and (-30, 30), the left arc from the
    // row's 2.473303 to 3.809882 follows, then pushRange keeps
    // (-30, -30) and (30, -30), then the right arc from the row's
    // 5.614896 to 6.951475. Each arc is count 6 on radius 15 about
    // (0, 0), each sample the reference's divided step
    // (SculptorTool.js 229-233).
    const arc = (a0: number, ae: number): { x: number; y: number }[] => {
      const samples: { x: number; y: number }[] = [];
      for (let i = 0; i <= 6; i += 1) {
        const a = (a0 * (6 - i) + i * ae) / 6;
        samples.push({ x: 15 * Math.cos(a), y: 15 * Math.sin(a) });
      }
      return samples;
    };
    const pushed = sculptPush(rotated, 0, 0, 15, 1, pressSide(rotated, 0, 0), UNBOUNDED);
    expectRing(pushed, [
      [30, 30],
      [-30, 30],
      ...arc(2.473303, 3.809882).map((point) => [point.x, point.y] as const),
      [-30, -30],
      [30, -30],
      ...arc(5.614896, 6.951475).map((point) => [point.x, point.y] as const),
    ]);
  });

  it("drops a point closer than minSpacing to the last kept point", () => {
    // The minSpacing drop's seam, exported from sculpt.ts only, not
    // from index.ts, per the lead ruling on the review's Question 3.
    // Scope 2's rule: on the clockwise working copy, any point closer
    // than minSpacing to its predecessor is dropped, the later point
    // of the pair going and the predecessor kept. The first line
    // drops (0.5, 0), 0.5 client px from (0, 0) at minSpacing 1. The
    // second pins "the predecessor kept" as the last kept point, not
    // the original neighbour: (0.6, 0) goes, and (1.2, 0) is 1.2 from
    // the last kept (0, 0), so it stays, though it is only 0.6 from
    // the dropped (0.6, 0).
    expect(dropBelowSpacing([{ x: 0, y: 0 }, { x: 0.5, y: 0 }, { x: 2, y: 0 }], 1)).toEqual([
      { x: 0, y: 0 },
      { x: 2, y: 0 },
    ]);
    expect(dropBelowSpacing([{ x: 0, y: 0 }, { x: 0.6, y: 0 }, { x: 1.2, y: 0 }], 1)).toEqual([
      { x: 0, y: 0 },
      { x: 1.2, y: 0 },
    ]);
  });

  it("drops a vertex the walk left, keeping the row's output verbatim", () => {
    // The row's first ring with one extra vertex (20, 30.5) after
    // (20, 30), per the lead ruling on the review's Question 3. The
    // added vertex is far outside the circle, so the walk, the
    // crossings and the arc are the row's unchanged, and the expected
    // output is the row's first case verbatim, 14 points, because the
    // drop removes (20, 30.5), 0.5 client px from its predecessor
    // (20, 30) on the clockwise working copy.
    const withSpike = [
      { x: -20, y: 5 },
      { x: 0, y: 5 },
      { x: 20, y: 5 },
      { x: 20, y: 30 },
      { x: 20, y: 30.5 },
      { x: -20, y: 30 },
    ];
    const pushed = sculptPush(withSpike, 0, 0, 10, 1, pressSide(withSpike, 0, 0), UNBOUNDED);
    expectRing(pushed, [
      [20, 5],
      [20, 30],
      [-20, 30],
      [-20, 5],
      [-8.9443, 4.4721],
      [-7.5857, 6.5159],
      [-5.7703, 8.1673],
      [-3.6073, 9.3267],
      [-1.2271, 9.9244],
      [1.2271, 9.9244],
      [3.6073, 9.3267],
      [5.7703, 8.1673],
      [7.5857, 6.5159],
      [8.9443, 4.4721],
    ]);
  });

  it("drops on the clockwise working copy before the reversal back", () => {
    // The row's second ring, the counter-clockwise one, with the same
    // extra vertex (20, 30.5) after (20, 30). Normalised clockwise,
    // the working copy holds (20, 30.5) before (20, 30), so the later
    // point of the pair is (20, 30) and the drop keeps the added
    // (20, 30.5). In the note's drawn order the pair would run the
    // other way and (20, 30.5) would go, so asserting the added point
    // in the output pins the drop running on the clockwise working
    // copy before the reversal back, the lead ruling's ordering
    // clause. The rest of the ring is the row's second case, its ten
    // samples in reverse order ahead of the kept corners.
    const reversedSpike = [
      { x: -20, y: 30 },
      { x: 20, y: 30 },
      { x: 20, y: 30.5 },
      { x: 20, y: 5 },
      { x: 0, y: 5 },
      { x: -20, y: 5 },
    ];
    const pushed = sculptPush(reversedSpike, 0, 0, 10, 1, pressSide(reversedSpike, 0, 0), UNBOUNDED);
    expectRing(pushed, [
      [8.9443, 4.4721],
      [7.5857, 6.5159],
      [5.7703, 8.1673],
      [3.6073, 9.3267],
      [1.2271, 9.9244],
      [-1.2271, 9.9244],
      [-3.6073, 9.3267],
      [-5.7703, 8.1673],
      [-7.5857, 6.5159],
      [-8.9443, 4.4721],
      [-20, 5],
      [-20, 30],
      [20, 30.5],
      [20, 5],
    ]);
  });

  it("returns null when the entry and exit angles are equal, leaving the ring unchanged", () => {
    // The row's fifth case. Ring (7, 9), (9, -1), (4, -6), (4, 10),
    // (4, 30), (-30, 30), (-30, -30), (30, -30), (30, 9), circle centre
    // (0, 0) and radius 10, press inside. The crossing midpoints (8, 4)
    // and (4, 2) both sit at angle 0.463648, so the gap guard decides
    // the equal-angle no-op and the push returns null and commits
    // nothing. The ring unchanged is the input not mutated, asserted
    // below, not a returned ring.
    const ring = [
      { x: 7, y: 9 },
      { x: 9, y: -1 },
      { x: 4, y: -6 },
      { x: 4, y: 10 },
      { x: 4, y: 30 },
      { x: -30, y: 30 },
      { x: -30, y: -30 },
      { x: 30, y: -30 },
      { x: 30, y: 9 },
    ];
    const untouched = ring.map((point) => ({ ...point }));
    expect(sculptPush(ring, 0, 0, 10, 1, pressSide(ring, 0, 0), UNBOUNDED)).toBeNull();
    expect(ring).toEqual(untouched);
  });

  it("returns null when a 1e-6 px vertex move opens a negative angle gap inside the tolerance", () => {
    // The lead ruling for review pass 2: entry and exit angles whose gap,
    // measured modulo 2 pi so a gap wrapping across 0 and 2 pi counts, is
    // at most 1e-5 rad are equal and the push is a no-op. The row's fifth
    // case with its vertex (4, 10) moved to (4.000001, 10): the exit
    // midpoint becomes (4.0000005, 2), whose angle is atan2(2, 4.0000005),
    // and the gap to the entry angle atan2(4, 8) is -5e-8 rad. Under the
    // exact equality the fifth case's bit-identical angles hide, that gap
    // gives count 26 and a 34-point full lap instead of null.
    const ring = [
      { x: 7, y: 9 },
      { x: 9, y: -1 },
      { x: 4, y: -6 },
      { x: 4.000001, y: 10 },
      { x: 4, y: 30 },
      { x: -30, y: 30 },
      { x: -30, y: -30 },
      { x: 30, y: -30 },
      { x: 30, y: 9 },
    ];
    const untouched = ring.map((point) => ({ ...point }));
    expect(sculptPush(ring, 0, 0, 10, 1, pressSide(ring, 0, 0), UNBOUNDED)).toBeNull();
    expect(ring).toEqual(untouched);
  });

  it("returns null when a 1e-6 px vertex move opens a positive angle gap inside the tolerance", () => {
    // The same row ring with the vertex moved the other way, to
    // (3.999999, 10): the exit midpoint becomes (3.9999995, 2) and the
    // gap to the entry angle is +5e-8 rad, still inside the ruling's
    // 1e-5, so the push is a no-op exactly as the unperturbed fifth case
    // is. Under exact equality the gap gives count 1 and an 8-point ring.
    const ring = [
      { x: 7, y: 9 },
      { x: 9, y: -1 },
      { x: 4, y: -6 },
      { x: 3.999999, y: 10 },
      { x: 4, y: 30 },
      { x: -30, y: 30 },
      { x: -30, y: -30 },
      { x: 30, y: -30 },
      { x: 30, y: 9 },
    ];
    const untouched = ring.map((point) => ({ ...point }));
    expect(sculptPush(ring, 0, 0, 10, 1, pressSide(ring, 0, 0), UNBOUNDED)).toBeNull();
    expect(ring).toEqual(untouched);
  });

  it("returns null when the equal-angle gap wraps across 0 and 2 pi", () => {
    // The ruling measures the gap modulo 2 pi, so a gap wrapping across
    // 0 and 2 pi counts as equal. The row's fifth case with its vertex
    // (4, 10) moved to (4.000001, 10), rotated by minus the shared angle
    // atan2(4, 8) about the circle centre, a rotation that is not new
    // geometry: the circle, the press and both crossings are unchanged
    // and the entry angle moves to 0 while the exit angle moves to
    // -5e-8 rad, which normalises to 2 pi - 5e-8, so the two angles
    // straddle 0 and 2 pi. A plain |a1 - a0| comparison would see a
    // 2 pi gap and lap the circle, so this pins the modulo measurement.
    const shared = Math.atan2(4, 8);
    const cos = Math.cos(shared);
    const sin = Math.sin(shared);
    const ring = [
      { x: 7, y: 9 },
      { x: 9, y: -1 },
      { x: 4, y: -6 },
      { x: 4.000001, y: 10 },
      { x: 4, y: 30 },
      { x: -30, y: 30 },
      { x: -30, y: -30 },
      { x: 30, y: -30 },
      { x: 30, y: 9 },
    ].map((point) => ({
      x: point.x * cos + point.y * sin,
      y: -point.x * sin + point.y * cos,
    }));
    const untouched = ring.map((point) => ({ ...point }));
    expect(sculptPush(ring, 0, 0, 10, 1, pressSide(ring, 0, 0), UNBOUNDED)).toBeNull();
    expect(ring).toEqual(untouched);
  });

  it("commits a push whose equal-angle gap sits just outside the tolerance, negative side", () => {
    // The pass 3 defect D1 pin, the upper bound of the pass 2 ruling's
    // 1e-5 rad tolerance. The row's fifth case with its vertex (4, 10)
    // moved to (4.00022, 10): the exit midpoint becomes (4.00011, 2),
    // whose angle is atan2(2, 4.00011), and the gap to the entry angle
    // atan2(4, 8) is about -1.1e-5 rad, measured -1.0999758e-5 with the
    // review's pin.mjs, just past the tolerance's 1e-5 bound, so the
    // angles are not equal and the push commits. The press stays
    // inside, the internal arc runs the increasing long way round,
    // count 26, and the pushed ring has the 34 points the review
    // measured against the literal reference, which this port agrees
    // with. Under a tolerance of 1e-4 the gap would count as equal and
    // the push would be a silent no-op, which is the failure D1 names.
    // The row's ring, one vertex moved, no new geometry.
    const ring = [
      { x: 7, y: 9 },
      { x: 9, y: -1 },
      { x: 4, y: -6 },
      { x: 4.00022, y: 10 },
      { x: 4, y: 30 },
      { x: -30, y: 30 },
      { x: -30, y: -30 },
      { x: 30, y: -30 },
      { x: 30, y: 9 },
    ];
    const untouched = ring.map((point) => ({ ...point }));
    const pushed = sculptPush(ring, 0, 0, 10, 1, pressSide(ring, 0, 0), UNBOUNDED);
    expect(pushed).not.toBeNull();
    expect(pushed).toHaveLength(34);
    expect(ring).toEqual(untouched);
  });

  it("commits a push whose equal-angle gap sits just outside the tolerance, positive side", () => {
    // The same bound pinned the other way. The row's fifth case with
    // its vertex (4, 10) moved to (3.99978, 10): the exit midpoint
    // becomes (3.99989, 2) and the gap to the entry angle is about
    // +1.1e-5 rad, measured +1.1000242e-5 with the review's pin.mjs,
    // just past the tolerance's 1e-5 bound, so the push commits. The
    // internal arc takes the short way, count 1, and the pushed ring
    // has the 8 points the review measured against the literal
    // reference, which this port agrees with. The row's ring, one
    // vertex moved, no new geometry.
    const ring = [
      { x: 7, y: 9 },
      { x: 9, y: -1 },
      { x: 4, y: -6 },
      { x: 3.99978, y: 10 },
      { x: 4, y: 30 },
      { x: -30, y: 30 },
      { x: -30, y: -30 },
      { x: 30, y: -30 },
      { x: 30, y: 9 },
    ];
    const untouched = ring.map((point) => ({ ...point }));
    const pushed = sculptPush(ring, 0, 0, 10, 1, pressSide(ring, 0, 0), UNBOUNDED);
    expect(pushed).not.toBeNull();
    expect(pushed).toHaveLength(8);
    expect(ring).toEqual(untouched);
  });

  it("keeps the 1e-5 point guard on a 5e-6 px entry and exit vertex pair", () => {
    // The pass 2 nitpick N1 pin. The row's first ring with its inside
    // vertex (0, 5) moved to the circle's edge at (9.999998, 0), still
    // inside, and its next vertex (20, 5) moved to (10.000003, 0), 5e-6 px
    // past it and outside. The circle centre (0, 0) and radius 10 stay
    // the row's, the press stays external, and the entry and exit
    // vertices the guard compares are exactly 5e-6 px apart straddling
    // the circle, inside the guard's 1e-5 but not equal, so the guard
    // takes its early return and pushes no arc samples: the spike vertex
    // is removed and the ring closes straight across it, the four kept
    // points below. Under exact equality the guard would miss and the
    // arc would add count 11 plus one, 12 samples.
    const ring = [
      { x: -20, y: 5 },
      { x: 9.999998, y: 0 },
      { x: 10.000003, y: 0 },
      { x: 20, y: 30 },
      { x: -20, y: 30 },
    ];
    expectRing(sculptPush(ring, 0, 0, 10, 1, pressSide(ring, 0, 0), UNBOUNDED), [
      [10.000003, 0],
      [20, 30],
      [-20, 30],
      [-20, 5],
    ]);
  });

  it("returns null when the pushed ring would keep fewer than three points", () => {
    // The pass 3 lead ruling and its nitpick N1: a push whose result
    // would have fewer than three points returns null, because a closed
    // contour of fewer than three points has no area and the page could
    // not remeasure it, a stated departure, the reference returning such
    // a ring. The review's three-point ring, the row's first ring with
    // its inside vertex (0, 5) moved to the circle's edge at
    // (9.999998, 0) and its next vertex (20, 5) moved to (10.000003, 0),
    // 5e-6 px past it and outside: the point guard's 1e-5 takes its
    // early return, the push adds no arc samples and the result would
    // keep two points, so the push is refused and commits nothing.
    const ring = [
      { x: -20, y: 5 },
      { x: 9.999998, y: 0 },
      { x: 10.000003, y: 0 },
    ];
    const untouched = ring.map((point) => ({ ...point }));
    expect(sculptPush(ring, 0, 0, 10, 1, pressSide(ring, 0, 0), UNBOUNDED)).toBeNull();
    expect(ring).toEqual(untouched);
  });

  it("returns null when the minSpacing drop would leave fewer than three points", () => {
    // The same ruling's other path into the guard. The row's first ring
    // pushes 14 points, and a minSpacing far larger than the ring's
    // diameter keeps only the pushed ring's first point, (20, 5), the
    // point the splice starts from at the last exit's relIndex, so the
    // result would keep one point and the push is refused and commits
    // nothing, where the reference returns that one-point ring.
    const untouched = externalRing.map((point) => ({ ...point }));
    expect(sculptPush(externalRing, 0, 0, 10, 1000, pressSide(externalRing, 0, 0), UNBOUNDED)).toBeNull();
    expect(externalRing).toEqual(untouched);
  });

  it("commits a push whose result is exactly three points", () => {
    // Review pass 4 D1: the fewer-than-three guard is pinned from above
    // too, since a pushed ring of exactly three points is a valid closed
    // contour the guard must commit. The input is an exact integer ring
    // of 13 points with the cursor centre (-2.0352718234062195,
    // -4.847538471221924), radius 12.641392469406128 and minSpacing 1,
    // copied from the review's selfIntInt sweep, chosen so the push's
    // result is exactly three points. The expected ring is the
    // reference's own output for this input, cornerstone3D 5.8.2's
    // SculptorTool.js 97-309 walk with closed = true transcribed
    // literally and run by the review, never the port's, and the
    // reference is the cited source, the sculptor push being a UI
    // interaction rule with no PS3.3 object behind it.
    const ring = [
      { x: 9, y: 18 },
      { x: 20, y: 3 },
      { x: -26, y: -18 },
      { x: 30, y: 0 },
      { x: -14, y: 9 },
      { x: -22, y: -13 },
      { x: 8, y: 22 },
      { x: 8, y: -8 },
      { x: 19, y: 28 },
      { x: -7, y: -15 },
      { x: 1, y: -29 },
      { x: -26, y: -6 },
      { x: -1, y: -22 },
    ];
    expectRing(
      sculptPush(ring, -2.0352718234062195, -4.847538471221924, 12.641392469406128, 1, pressSide(ring, -2.0352718234062195, -4.847538471221924), UNBOUNDED),
      [
        [19, 28],
        [5.270117505338077, 5.469248350314466],
        [7.10353707426647, 3.886703081275721],
      ],
    );
  });

  it("refuses a push with no mark vertex within the radius", () => {
    // The state table's refusal row for the sculptor drag, no mark
    // within the radius, the drag does nothing and commits no entry.
    // The row's first ring keeps its nearest vertex (0, 5) five client
    // px from the centre, so a radius of 3 crosses nothing.
    expect(sculptPush(externalRing, 0, 0, 3, 1, pressSide(externalRing, 0, 0), UNBOUNDED)).toBeNull();
  });

  it("refuses non-finite input, a non-positive radius and a short ring", () => {
    // The module's refusal style, the same non-finite and non-positive
    // refusals sculptVertex and eraseNearest apply, since the row gives
    // client space inputs only and names no further refusal. The rows
    // whose refusal fires before the side is read, the press non-finite,
    // the ring too short for sculptExternal to answer or a ring point
    // non-finite, pass the literal true for the side, because the
    // refusal fires before external is read and the value never matters,
    // and the others pass sculptExternal's own answer for the same
    // press.
    expect(sculptPush(externalRing, Number.NaN, 0, 10, 1, true, UNBOUNDED)).toBeNull();
    expect(sculptPush(externalRing, 0, Number.NaN, 10, 1, true, UNBOUNDED)).toBeNull();
    expect(sculptPush(externalRing, 0, 0, 0, 1, pressSide(externalRing, 0, 0), UNBOUNDED)).toBeNull();
    expect(sculptPush(externalRing, 0, 0, -1, 1, pressSide(externalRing, 0, 0), UNBOUNDED)).toBeNull();
    expect(sculptPush(externalRing, 0, 0, Number.POSITIVE_INFINITY, 1, pressSide(externalRing, 0, 0), UNBOUNDED)).toBeNull();
    expect(sculptPush(externalRing, 0, 0, 10, Number.NaN, pressSide(externalRing, 0, 0), UNBOUNDED)).toBeNull();
    expect(sculptPush(externalRing.slice(0, 2), 0, 0, 10, 1, true, UNBOUNDED)).toBeNull();
    expect(
      sculptPush(
        [{ x: Number.NaN, y: 5 }, ...externalRing.slice(1)],
        0,
        0,
        10,
        1,
        true,
        UNBOUNDED,
      ),
    ).toBeNull();
    // The extent refusal, the lead ruling after review pass 3, D1: a
    // bounds object that is not finite or whose bounds cross refuses with
    // null, the same outcome as the other refusals, the ring unchanged
    // and no entry committed.
    expect(
      sculptPush(externalRing, 0, 0, 10, 1, true, {
        minX: Number.NaN,
        minY: 0,
        maxX: 10,
        maxY: 10,
      }),
    ).toBeNull();
    expect(
      sculptPush(externalRing, 0, 0, 10, 1, true, {
        minX: 0,
        minY: Number.POSITIVE_INFINITY,
        maxX: 10,
        maxY: 10,
      }),
    ).toBeNull();
    expect(
      sculptPush(externalRing, 0, 0, 10, 1, true, { minX: 10, minY: 0, maxX: 0, maxY: 10 }),
    ).toBeNull();
    expect(
      sculptPush(externalRing, 0, 0, 10, 1, true, { minX: 0, minY: 10, maxX: 10, maxY: 0 }),
    ).toBeNull();
  });

  it("skips every selection whose result has negative signed area through the seam", () => {
    // The lead ruling for implementation slice A2, the every-selection-
    // skipped no-op is tested through a seam, not a ring, because none
    // of the five hand-computed rings leaves two selections unmerged.
    // The push exposes sculptApplySelections, which takes the selections
    // directly and is not exported from packages/core/src/index.ts. The
    // test drives the row's first ring twice through the far-side
    // pairing the row's second case names, entry index 2 at angle
    // 0.463648 and exit index 1 at angle 2.677945 with relIndex 6,
    // whose arc takes aeAlt = -3.605240 with count 17. Each result's
    // signed area is negative, so both selections are skipped and the
    // ring is unchanged. No new ring is derived.
    const untouched = externalRing.map((point) => ({ ...point }));
    const selection: SculptIntersection[] = [
      { isEnter: true, index: 2, angle: 0.463648 },
      { isEnter: false, index: 1, relIndex: 6, angle: 2.677945 },
    ];
    expect(
      sculptApplySelections(externalRing, [selection, selection.slice()], true, 0, 0, 10),
    ).toBeNull();
    expect(externalRing).toEqual(untouched);
  });

  it("keeps the captured edge push inside the image, spaced, and never shrunk", () => {
    // F-284 review pass 3, D1, the lead ruling. The S5 browser row's edge
    // push, replayed as the chained sculptPush calls the page's drag makes,
    // in client px: the drawn loop stands two columns from the right edge
    // of the 128 column synthetic, the press inside it carries the cursor
    // circle past the edge, and the drag walks outward across column 128.
    // Three properties, each the ruling's: no returned point outside the
    // image extent, the Columns (0028,0011) and Rows (0028,0010) of PS3.3
    // C.7.6.3, here in the client px the page's imageToClient maps them to,
    // the contour points being the drawn polygon path of PS3.3
    // C.18.6.1.2 POLYLINE the page mapped in, no two neighbouring returned
    // points under the 1 client px spacing floor, AC2's rejected list, and
    // no notch, the region never shrinking while the drag pushes outward,
    // which is what the external or internal choice fixed at the press
    // buys, because a boundary clamped on the image edge leaves the cursor
    // centre outside the ring, where a per-move containment would take the
    // external arc and push the contour back into the picture. The loop's
    // corners, the press at (125, 24) and the drag's end at (140, 24) are
    // the browser row's, and the scale is that capture's 5.2753 client px
    // per image px, review pass 3. The press sits one column and four rows
    // from the loop's nearest corner vertex, so the radius is the page's
    // press rule, hypot(1, 4) image px scaled, and the circle reaches past
    // the 128 column edge from the press. The last neighbour pair is not
    // asserted, because the spacing pass is linear over the indices and
    // the first point has no predecessor in it. The notch guard is a
    // measured tolerance on this drag, not a bound derived from the
    // rule, the lead ruling after review pass 4, S2: 1 client px2,
    // against the seam's worst one-step dip measured 0.6054 client px2
    // across this drag with the dist build, review pass 4, about 1.65
    // times headroom, the seam being a crossing midpoint sample landing
    // just inside the edge, while the per-move containment this row
    // exists to refuse bit 623.427 client px2 off the same drag in one
    // step, the review's captured notch.
    const scale = 5.2753;
    const extent = { minX: 0, minY: 0, maxX: 128 * scale, maxY: 96 * scale };
    const at = (x: number, y: number) => ({ x: x * scale, y: y * scale });
    const drawn = [at(118, 20), at(126, 20), at(126, 28), at(118, 28)];
    const radius = Math.hypot(1, 4) * scale;
    const shoelace = (ring: readonly { x: number; y: number }[]) => {
      let twice = 0;
      for (let index = 0; index < ring.length; index += 1) {
        const a = ring[index] as { x: number; y: number };
        const b = ring[(index + 1) % ring.length] as { x: number; y: number };
        twice += a.x * b.y - b.x * a.y;
      }
      return Math.abs(twice) / 2;
    };
    let ring: readonly { x: number; y: number }[] = drawn;
    let area = shoelace(drawn);
    const drawnArea = area;
    for (let step = 0; step <= 30; step += 1) {
      const cursor = at(125 + step * 0.5, 24);
      const pushed = sculptPush(ring, cursor.x, cursor.y, radius, 1, false, extent);
      if (pushed === null) continue;
      ring = pushed;
      for (const point of ring) {
        expect(point.x).toBeGreaterThanOrEqual(extent.minX);
        expect(point.x).toBeLessThanOrEqual(extent.maxX);
        expect(point.y).toBeGreaterThanOrEqual(extent.minY);
        expect(point.y).toBeLessThanOrEqual(extent.maxY);
      }
      for (let index = 0; index + 1 < ring.length; index += 1) {
        const a = ring[index] as { x: number; y: number };
        const b = ring[index + 1] as { x: number; y: number };
        expect(Math.hypot(b.x - a.x, b.y - a.y)).toBeGreaterThanOrEqual(1);
      }
      const next = shoelace(ring);
      expect(next).toBeGreaterThanOrEqual(area - 1);
      area = next;
    }
    // The push reached the clamped edge and the region grew, so the row
    // proves the three properties against a push that actually happened:
    // the boundary rode the cursor out to the 128 column edge and stayed
    // there, and the drawn 8 by 8 loop's 64 image px2 grew with it.
    expect(Math.max(...ring.map((point) => point.x))).toBe(extent.maxX);
    expect(area).toBeGreaterThan(drawnArea);
  });

  it("takes the press's external decision once, outside or inside the ring", () => {
    // F-284 review pass 3, D1, the lead ruling: the external or internal
    // choice is decided at the press and kept for the whole drag, so the
    // page asks the rule once per press and passes the answer to every
    // push of the drag. The ring spans x -20 to 20 and y 5 to 30, so the
    // centre (0, 10) sits inside it and the answer is internal, the
    // centre (0, 0) below the ring's bottom edge sits outside it and the
    // answer is external, and the refusals mirror sculptPush's own.
    expect(sculptExternal(externalRing, 0, 10)).toBe(false);
    expect(sculptExternal(externalRing, 0, 0)).toBe(true);
    expect(sculptExternal(externalRing, Number.NaN, 10)).toBeNull();
    expect(sculptExternal(externalRing, 0, Number.NaN)).toBeNull();
    expect(sculptExternal(externalRing.slice(0, 2), 0, 10)).toBeNull();
    expect(sculptExternal([{ x: Number.NaN, y: 5 }, ...externalRing.slice(1)], 0, 10)).toBeNull();
  });
});
