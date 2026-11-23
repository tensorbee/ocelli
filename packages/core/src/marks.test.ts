/**
 * @vitest-environment jsdom
 */
import { describe, expect, it } from "vitest";

import { createAnnotationLayer } from "./annotation.js";
import {
  MARK_REFUSALS,
  SPLINE_ADD_DISTANCE_PX,
  SPLINE_DELETE_DISTANCE_PX,
  arrowMark,
  etdrsMarks,
  etdrsRegion,
  keyImageMark,
  labelMark,
  nearestControlPointIndex,
} from "./index.js";

const POSITIVE_BARB = { x: 7.834936490538903, y: -1.2499999999999998 };
const NEGATIVE_BARB = { x: 7.834936490538903, y: 1.2499999999999998 };

describe("display marks", () => {
  it("the_horizontal_arrow_barbs_are_hand_computed", () => {
    const built = arrowMark("arrow", { x: 0, y: 0 }, { x: 10, y: 0 }, null);
    expect(built).toEqual({
      ok: true,
      mark: {
        id: "arrow",
        points: [
          { x: 0, y: 0 },
          { x: 10, y: 0 },
          POSITIVE_BARB,
          { x: 10, y: 0 },
          NEGATIVE_BARB,
        ],
        text: null,
        visible: true,
        locked: false,
        selected: false,
        completed: true,
      },
    });
    expect(arrowMark(" ", { x: 0, y: 0 }, { x: Number.NaN, y: 0 }, " ")).toEqual({
      ok: false,
      refusal: "blank-id",
    });
    expect(arrowMark("arrow", { x: 0, y: 0 }, { x: Number.NaN, y: 0 }, " ")).toEqual({
      ok: false,
      refusal: "blank-text",
    });
    expect(arrowMark("arrow", { x: 0, y: 0 }, { x: Number.NaN, y: 0 }, null)).toEqual({
      ok: false,
      refusal: "frame",
    });
  });

  it("a_zero_shaft_is_degenerate", () => {
    expect(arrowMark("arrow", { x: 1, y: 2 }, { x: 1, y: 2 }, null)).toEqual({
      ok: false,
      refusal: "degenerate",
    });
  });

  it("a_blank_label_is_refused", () => {
    expect(labelMark(" ", { x: Number.NaN, y: 2 }, " ")).toEqual({
      ok: false,
      refusal: "blank-id",
    });
    expect(labelMark("label", { x: Number.NaN, y: 2 }, " ")).toEqual({
      ok: false,
      refusal: "blank-text",
    });
    expect(labelMark("label", { x: Number.NaN, y: 2 }, "mm")).toEqual({
      ok: false,
      refusal: "frame",
    });
    expect(labelMark("label", { x: 1, y: 2 }, "mm")).toEqual({
      ok: true,
      mark: {
        id: "label",
        points: [{ x: 1, y: 2 }],
        text: "mm",
        visible: true,
        locked: false,
        selected: false,
        completed: true,
      },
    });
  });

  it("a_key_image_is_the_text_key", () => {
    const first = keyImageMark("key", { x: 4, y: 5 });
    const second = keyImageMark("key", { x: 4, y: 5 });
    expect(first).toEqual(second);
    expect(first).toEqual({
      ok: true,
      mark: {
        id: "key",
        points: [{ x: 4, y: 5 }],
        text: "KEY",
        visible: true,
        locked: false,
        selected: false,
        completed: true,
      },
    });
    expect(keyImageMark(" ", { x: 4, y: 5 })).toEqual({ ok: false, refusal: "blank-id" });
    expect(keyImageMark("key", { x: Number.NaN, y: 5 })).toEqual({
      ok: false,
      refusal: "frame",
    });
  });

  it("the_etdrs_regions_follow_the_radii", () => {
    expect(etdrsRegion(0, 0, true)).toBe("central");
    expect(etdrsRegion(0, 0, false)).toBe("central");
    expect(etdrsRegion(1, 1, true)).toBe("inner superior");
    expect(etdrsRegion(1, 1, false)).toBe("inner superior");
    expect(etdrsRegion(0, 0.5, true)).toBe("inner superior");
    expect(etdrsRegion(0, 1.5, true)).toBe("outer superior");
    expect(etdrsRegion(1, 0, true)).toBe("inner temporal");
    expect(etdrsRegion(1, 0, false)).toBe("inner nasal");
    expect(etdrsRegion(Number.NaN, 0, true)).toBe("frame");
  });

  it("outside_the_outer_radius_is_outside", () => {
    expect(etdrsRegion(4, 0, true)).toBe("outside");
    expect(etdrsRegion(0, 3, false)).toBe("outside");
  });

  it("the_page_row_sign_flip_reads_superior_above_the_centre", () => {
    // P1-AC5's readout rule, N3. Image rows grow downward, so a point
    // above the centre has a negative dyMm, and the page flips the sign
    // before `etdrsRegion`, which answers superior for a positive dyMm.
    // A point 2.0 mm above the centre is in the outer ring, 1.5 to 3 mm.
    expect(etdrsRegion(0, 2.0, true)).toBe("outer superior");
    expect(etdrsRegion(0, -2.0, true)).toBe("outer inferior");
    // The 0.4 mm offset stays central and the 7 mm offset is outside.
    expect(etdrsRegion(0.4, 0, true)).toBe("central");
    expect(etdrsRegion(7, 0, true)).toBe("outside");
    // The laterality rule, OQ4's answer: L maps temporal to positive x
    // and R to negative, the face-on fundus convention, so the page
    // passes `temporalIsPositiveX` from Image Laterality (0020,0062).
    expect(etdrsRegion(1, 0, true)).toBe("inner temporal");
    expect(etdrsRegion(1, 0, false)).toBe("inner nasal");
  });

  it("the_outer_circle_starts_on_the_axis", () => {
    const centre = { x: 10, y: 20 };
    const drawn = etdrsMarks("grid", centre, 0.5, true);
    const flipped = etdrsMarks("grid", centre, 0.5, false);
    expect(drawn.ok).toBe(true);
    expect(flipped).toEqual(drawn);
    if (!drawn.ok) {
      return;
    }
    expect(drawn.marks.map((mark) => mark.id)).toEqual([
      "grid-c1",
      "grid-c3",
      "grid-c6",
      "grid-axis-0",
      "grid-axis-1",
      "grid-axis-2",
      "grid-axis-3",
    ]);
    const outer = drawn.marks[2];
    expect(outer).toBeDefined();
    if (outer === undefined) {
      return;
    }
    expect(outer.points).toHaveLength(33);
    expect(outer.points[0]).toEqual({ x: 16, y: 20 });
    expect(outer.points[32]).toEqual({ x: 16, y: 20 });
    // The four diagonal spokes, the reference's 45, 135, 225 and 315
    // degrees, run from the central circle's rim, inner 0.5 mm / 0.5 =
    // 1 px, to the outer circle's rim, outer 3 mm / 0.5 = 6 px. The
    // offsets are cos and sin of each degree, so the 45 degree spoke
    // starts one pixel of sqrt(1/2) = 0.7071067811865476 across and down.
    expect(drawn.marks[3]?.points).toEqual([
      { x: 10.707106781186548, y: 20.707106781186546 },
      { x: 14.242640687119286, y: 24.242640687119284 },
    ]);
    expect(drawn.marks[4]?.points).toEqual([
      { x: 9.292893218813452, y: 20.707106781186546 },
      { x: 5.757359312880715, y: 24.242640687119284 },
    ]);
    expect(drawn.marks[5]?.points).toEqual([
      { x: 9.292893218813452, y: 19.292893218813454 },
      { x: 5.757359312880714, y: 15.757359312880716 },
    ]);
    expect(drawn.marks[6]?.points).toEqual([
      { x: 10.707106781186548, y: 19.292893218813454 },
      { x: 14.242640687119284, y: 15.757359312880714 },
    ]);
    expect(etdrsMarks(" ", centre, Number.NaN, true)).toEqual({
      ok: false,
      refusal: "blank-id",
    });
    expect(etdrsMarks("grid", { x: Number.NaN, y: 20 }, 0.5, true)).toEqual({
      ok: false,
      refusal: "frame",
    });
    expect(etdrsMarks("grid", centre, 0, true)).toEqual({
      ok: false,
      refusal: "degenerate",
    });
  });

  it("the_spline_control_point_distances_are_the_reference_s", () => {
    // P1-AC13's distance rules, SplineROITool.js 23 to 30:
    // controlPointAdditionDistance 6 and controlPointDeletionDistance 6.
    // The nearest control point within the distance wins, an equal
    // distance keeps the earlier index, and a point out of reach answers
    // -1.
    expect(SPLINE_ADD_DISTANCE_PX).toBe(6);
    expect(SPLINE_DELETE_DISTANCE_PX).toBe(6);
    const points = [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 10, y: 10 },
    ];
    // hypot(3, 4) = 5, within 6 of the second point.
    expect(nearestControlPointIndex(points, { x: 13, y: 4 }, 6)).toBe(1);
    // hypot(3, 4) = 5, outside 4.
    expect(nearestControlPointIndex(points, { x: 13, y: 4 }, 4)).toBe(-1);
    // hypot(5, 0) = 5 from both the first and the second: the earlier
    // index stays.
    expect(nearestControlPointIndex(points, { x: 5, y: 0 }, 6)).toBe(0);
    // A negative or non-finite distance refuses.
    expect(nearestControlPointIndex(points, { x: 0, y: 0 }, -1)).toBe(-1);
    expect(nearestControlPointIndex(points, { x: 0, y: 0 }, Number.NaN)).toBe(-1);
    // A non-finite control point is out of reach.
    expect(
      nearestControlPointIndex([{ x: Number.NaN, y: 0 }], { x: 0, y: 0 }, 6),
    ).toBe(-1);
  });

  it("the_layer_draws_the_arrow_polyline", () => {
    const built = arrowMark("arrow", { x: 0, y: 0 }, { x: 10, y: 0 }, null);
    expect(built.ok).toBe(true);
    if (!built.ok) {
      return;
    }
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    const synced = createAnnotationLayer(svg, () => undefined).sync([built.mark]);
    expect(synced).toEqual({ ok: true });
    expect(svg.querySelector("polyline")?.getAttribute("points")).toBe(
      "0,0 10,0 7.834936490538903,-1.2499999999999998 10,0 7.834936490538903,1.2499999999999998",
    );
  });

  it("refusals stay in check order", () => {
    expect(MARK_REFUSALS).toEqual(["blank-id", "blank-text", "frame", "degenerate"]);
  });
});
