import { describe, expect, it } from "vitest";

import { eraseNearest, markNearGeometry, mipIndex, sculptVertex } from "./sculpt.js";
import type { MarkNearKind } from "./sculpt.js";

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
  it("measures a point distance for probe and text marks", () => {
    // PS3.3 C.18.6.1.2: POINT is one (column,row) pair. The probe's point
    // is (3, 4) and the click is (0, 0), so the distance is the 3-4-5
    // hypotenuse, 5, inside the eraser's 10 client px radius.
    const probe = [{ x: 3, y: 4 }];
    expect(markNearGeometry(probe, "probe", 0, 0, 10)).toBe(true);
    expect(markNearGeometry(probe, "probe", 0, 0, 4)).toBe(false);
    // The text anchor is (0, 0) and the click is (12, 5), the 5-12-13
    // triangle. 13 equals the radius and an equal distance is near.
    const text = [{ x: 0, y: 0 }];
    expect(markNearGeometry(text, "text", 12, 5, 13)).toBe(true);
    expect(markNearGeometry(text, "text", 12, 5, 12)).toBe(false);
    // The nearest of the mark's points decides.
    const two = [
      { x: 100, y: 100 },
      { x: 3, y: 4 },
    ];
    expect(markNearGeometry(two, "probe", 0, 0, 10)).toBe(true);
  });

  it("measures segment distances for length, height and arrow", () => {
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
    // The height runs (0, 0) to (0, 12). The click (5, 6) is 5 away.
    const height = [
      { x: 0, y: 0 },
      { x: 0, y: 12 },
    ];
    expect(markNearGeometry(height, "height", 5, 6, 5)).toBe(true);
    expect(markNearGeometry(height, "height", 5, 6, 4)).toBe(false);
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
  });

  it("measures the four edges of a rect", () => {
    // The corners are (0, 0), (10, 0), (10, 6) and (0, 6). The click
    // (15, 3) is 5 from the right edge. The click (5, -4) is 4 from the
    // bottom edge but hypot(5, 4), about 6.4, from the first corner, so
    // a representative-point test would miss it. The click (5, 9) is 3
    // from the top edge.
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
    // The click (5, -6) is 6 from the bottom edge.
    expect(markNearGeometry(square, "contour", 5, -6, 6)).toBe(true);
    expect(markNearGeometry(square, "contour", 5, -6, 5)).toBe(false);
    // The spline's near geometry is the polygon path of its points.
    expect(markNearGeometry(square, "spline", -6, 5, 7)).toBe(true);
    expect(markNearGeometry(square, "spline", -6, 5, 5)).toBe(false);
    // The livewire's right edge is 10 from the click (20, 5).
    expect(markNearGeometry(square, "livewire", 20, 5, 10)).toBe(true);
    expect(markNearGeometry(square, "livewire", 20, 5, 9)).toBe(false);
  });

  it("measures the analytic distance to a circle's outline", () => {
    // PS3.3 C.18.6.1.2: CIRCLE is two pairs, the centre then a point on
    // the circle. The centre is (0, 0) and the rim point (50, 0), so the
    // radius is 50 and the near distance is the click's distance from
    // the centre minus 50. The ETDRS grid's near geometry is its outer
    // circle, the 3 mm ring of OUTER_RADIUS_MM at marks.ts, which the
    // page maps as a CIRCLE pair too.
    const circle = [
      { x: 0, y: 0 },
      { x: 50, y: 0 },
    ];
    expect(markNearGeometry(circle, "circle", 58, 0, 10)).toBe(true);
    expect(markNearGeometry(circle, "circle", 62, 0, 10)).toBe(false);
    expect(markNearGeometry(circle, "circle", 0, -57, 10)).toBe(true);
    expect(markNearGeometry(circle, "circle", 0, 0, 10)).toBe(false);
    // An equal distance is near, as in eraseNearest.
    expect(markNearGeometry(circle, "circle", 60, 0, 10)).toBe(true);
    expect(markNearGeometry(circle, "etdrs", 58, 0, 10)).toBe(true);
    expect(markNearGeometry(circle, "etdrs", 62, 0, 10)).toBe(false);
  });

  it("measures the analytic distance to an ellipse's outline", () => {
    // PS3.3 C.18.6.1.2: ELLIPSE is four pairs, the major axis endpoints
    // then the minor, the reading sr.ts already encodes. The analytic
    // distance is measured from the click to the outline along the ray
    // from the centre through the click, which is exact on both axes,
    // and from the centre it is the minor semi-axis. The major (20, 20)
    // to (20, 60) gives the centre (20, 40) and semi-axis 20, the minor
    // (10, 40) to (30, 40) gives semi-axis 10.
    const ellipse = [
      { x: 20, y: 20 },
      { x: 20, y: 60 },
      { x: 10, y: 40 },
      { x: 30, y: 40 },
    ];
    // The click (20, 65) is 25 along the major axis, past the outline at
    // 20 by a factor of 1.25, so the distance is 25 times 0.25 / 1.25, 5.
    expect(markNearGeometry(ellipse, "ellipse", 20, 65, 10)).toBe(true);
    // The click (20, 80) is 40 along the major axis, a factor of 2, so
    // the distance is 40 times 1 / 2, 20, outside a radius of 10.
    expect(markNearGeometry(ellipse, "ellipse", 20, 80, 10)).toBe(false);
    // The click (35, 40) is 15 along the minor axis, a factor of 1.5, so
    // the distance is 15 times 0.5 / 1.5, 5.
    expect(markNearGeometry(ellipse, "ellipse", 35, 40, 10)).toBe(true);
    expect(markNearGeometry(ellipse, "ellipse", 35, 40, 4)).toBe(false);
    // From the centre the distance is the minor semi-axis, 10, and an
    // equal distance is near.
    expect(markNearGeometry(ellipse, "ellipse", 20, 40, 10)).toBe(true);
    // A second ellipse, major (100, 0) to (140, 0) and minor (120, -8)
    // to (120, 8), centre (120, 0), semi-axes 20 and 8.
    const wide = [
      { x: 100, y: 0 },
      { x: 140, y: 0 },
      { x: 120, y: -8 },
      { x: 120, y: 8 },
    ];
    // The click (145, 0) is 25 along the major axis, a factor of 1.25,
    // so the distance is 25 times 0.25 / 1.25, 5.
    expect(markNearGeometry(wide, "ellipse", 145, 0, 10)).toBe(true);
    // The click (155, 0) is 35 along the major axis, a factor of 1.75,
    // so the distance is 35 times 0.75 / 1.75, 15.
    expect(markNearGeometry(wide, "ellipse", 155, 0, 10)).toBe(false);
    // The click (120, 11) is 11 along the minor axis, a factor of 1.375,
    // so the distance is 11 times 0.375 / 1.375, 3.
    expect(markNearGeometry(wide, "ellipse", 120, 11, 10)).toBe(true);
    // The click (126, 0) sits 6 along the major axis inside the outline,
    // so s is 0.3 and the ray from the centre through the click reaches
    // the outline 20 out, 14 beyond the click.
    expect(markNearGeometry(wide, "ellipse", 126, 0, 10)).toBe(false);
    expect(markNearGeometry(wide, "ellipse", 126, 0, 14)).toBe(true);
    // The click (150, 12) scales to u = 1.5 and w = 1.5, so s is about
    // 2.1213 and the click sits about 32.311 from the centre, giving a
    // distance of about 17.08.
    expect(markNearGeometry(wide, "ellipse", 150, 12, 10)).toBe(false);
    // The click (134, 8) scales to u = 0.7 and w = 1, so s is about
    // 1.2207 and the click sits about 16.125 from the centre, giving a
    // distance of about 2.91.
    expect(markNearGeometry(wide, "ellipse", 134, 8, 10)).toBe(true);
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
    // A circle of zero radius and an ellipse of zero major axis refuse.
    expect(
      markNearGeometry(
        [
          { x: 0, y: 0 },
          { x: 0, y: 0 },
        ],
        "circle",
        0,
        0,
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
