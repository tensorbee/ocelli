/** Actual inline page geometry and lens factor helpers in a CPU sandbox. No browser proof. */
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { describe, expect, it } from "vitest";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const source = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", source, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration).map(node => [node.name?.text, node.getText(parsed)]));

const status = { textContent: "" };

function harness() {
  const context = createContext({ Error, Number, Math, Infinity, isFinite, status });
  for (const node of parsed.statements) {
    if (ts.isVariableStatement(node) && node.declarationList.declarations.some(d => ts.isIdentifier(d.name)
      && (d.name.text === "LENS_FACTORS"))) runInContext(node.getText(parsed), context);
  }
  for (const name of ["rotatedExtents", "clientToImage", "imageToClient", "lensSamplePoint", "lensFactor"]) {
    const text = functions.get(name);
    if (!text) throw new Error("missing actual page function " + name);
    runInContext(text, context);
  }
  return {
    call(name: string, ...args: unknown[]): unknown {
      const fn = runInContext(name, context) as (...args: unknown[]) => unknown;
      return fn(...args);
    }
  };
}

/**
 * The synthetic's own frame, F-283 slice B: 128 columns by 96 rows at Pixel
 * Spacing 0.7\0.5 (src/synthetic.rs 43), where PS3.3 10.7.1.3 names element 0
 * the row spacing that scales the vertical extent, so the page aspect is row
 * over column and the aspect-corrected picture is 128 by 134.4
 * (96 * 0.7 / 0.5). The cell rectangle is a stand-in for the live one, and
 * scale 1 with no pan puts the image point (64, 48) at the cell centre.
 */
const CELL = { left: 100, top: 50, width: 400, height: 400, right: 500, bottom: 450 };
function fixture(rotation = 0) {
  return {
    imageWidth: 128,
    imageHeight: 96,
    aspectX: 1,
    aspectY: 1.4,
    scale: 1,
    // F-246's drawn-extent axis scales, which the mapping reads. With no
    // display-grey rounding the page sets them to scale times each aspect
    // (layoutViewport, pictureW and pictureH), so 1 and 1.4 here.
    cssScaleX: 1,
    cssScaleY: 1.4,
    panX: 0,
    panY: 0,
    rotation,
    flipH: false,
    flipV: false,
    dom: { cell: { getBoundingClientRect: () => CELL } }
  };
}

/** The page's nearest stored cell rule, value.rs 45-49: cell c on [c, c + 1). */
function cellOf(point: { x: number; y: number }) {
  return { column: Math.floor(point.x), row: Math.floor(point.y) };
}

describe("F283 actual rotatedExtents helper", () => {
  it("holds the exact swap at 0 and 90 degrees and the quadrant answers", () => {
    const p = harness();
    // At 0 the box is the aspect-corrected picture itself, bit for bit the
    // answer fitScale gave before the helper existed.
    expect(p.call("rotatedExtents", 128, 134.4, 0)).toEqual({ width: 128, height: 134.4 });
    expect(p.call("rotatedExtents", 128, 134.4, 180)).toEqual({ width: 128, height: 134.4 });
    // At 90 and 270 the exact swap, so the quadrant answers stay bit-equal.
    expect(p.call("rotatedExtents", 128, 134.4, 90)).toEqual({ width: 134.4, height: 128 });
    expect(p.call("rotatedExtents", 128, 134.4, 270)).toEqual({ width: 134.4, height: 128 });
  });
  it("answers the hand-computed bounding box at 30 and 210 degrees within 1e-12", () => {
    const p = harness();
    // w * abs(cos a) + h * abs(sin a) by w * abs(sin a) + h * abs(cos a) on
    // the aspect-corrected sizes, PS3.3 10.7.1.3 for the spacing order that
    // gives 134.4. 128 * cos 30 + 134.4 * sin 30 = 178.05125168440813 and
    // 128 * sin 30 + 134.4 * cos 30 = 180.39381426862855.
    const at30 = p.call("rotatedExtents", 128, 134.4, 30) as { width: number; height: number };
    expect(Math.abs(at30.width - 178.05125168440813)).toBeLessThanOrEqual(1e-12);
    expect(Math.abs(at30.height - 180.39381426862855)).toBeLessThanOrEqual(1e-12);
    // At 210 the same within 1e-12, because abs(cos 210) = cos 30 and
    // abs(sin 210) = sin 30.
    const at210 = p.call("rotatedExtents", 128, 134.4, 210) as { width: number; height: number };
    expect(Math.abs(at210.width - at30.width)).toBeLessThanOrEqual(1e-12);
    expect(Math.abs(at210.height - at30.height)).toBeLessThanOrEqual(1e-12);
    // The plain 91 by 96 formula pair of oneToOneExtents' device grid, a
    // formula case only: fitScale never receives that pair.
    const plain = p.call("rotatedExtents", 91, 96, 30) as { width: number; height: number };
    expect(Math.abs(plain.width - 126.80831174438393)).toBeLessThanOrEqual(1e-12);
    expect(Math.abs(plain.height - 128.6384387633061)).toBeLessThanOrEqual(1e-12);
  });
});

describe("F283 actual lens sampling rule", () => {
  it("samples page x 76.0 for the CSS offset +24 at scale 1, factor 2 and ratio-independent points", () => {
    const p = harness();
    const vp = fixture();
    const centre = { x: 64, y: 48 };
    // CSS offset +24, divided by the factor 2, mapped through the page's own
    // clientToImage about the lens centre: page x 76.0, stored column 76.
    // Column 76 row 48 sits on the ring boundary, inside by <=, at 700 HU,
    // which the file window centre 40 width 400 LINEAR draws as the grey
    // byte 255 (PS3.3 C.11.2.1.2.1, 700 HU is above 40 - 0.5 + (400 - 1) / 2
    // = 239, src/synthetic.rs 84). The byte itself is proven in the browser
    // suite against the real grey.
    const at24 = p.call("lensSamplePoint", vp, centre, 24, 0, 2) as { x: number; y: number };
    expect(at24.x).toBeCloseTo(76.0, 12);
    expect(at24.y).toBeCloseTo(48, 12);
    expect(cellOf(at24)).toEqual({ column: 76, row: 48 });
    // CSS offsets +26 to +52 sample page x 77.0 to 90.0, stored columns 77
    // to 90, inside the lung at 82 plus or minus 8, -800 HU, grey byte 0
    // (-800 HU is at or below 40 - 0.5 - 199.5 = -160).
    for (let offset = 26; offset <= 52; offset += 2) {
      const point = p.call("lensSamplePoint", vp, centre, offset, 0, 2) as { x: number; y: number };
      expect(point.x).toBeCloseTo(offset / 2 + 64, 12);
      expect(cellOf(point).column).toBe(offset / 2 + 64);
    }
    // Odd +25 samples page x 76.5, the centre of stored column 76, whose
    // grey byte stays 255. A rule that treats integers as pixel centres
    // would read column 77 and grey 0 there, half a stored pixel off.
    const odd = p.call("lensSamplePoint", vp, centre, 25, 0, 2) as { x: number; y: number };
    expect(odd.x).toBeCloseTo(76.5, 12);
    expect(cellOf(odd).column).toBe(76);
    // The edge +26, page x 77.0 exactly, the floor rule gives to column 77.
    const edge = p.call("lensSamplePoint", vp, centre, 26, 0, 2) as { x: number; y: number };
    expect(edge.x).toBeCloseTo(77.0, 12);
    expect(cellOf(edge).column).toBe(77);
  });
  it("samples through the rotation and the aspect at 30 degrees within 1e-9", () => {
    const p = harness();
    const vp = fixture(30);
    const centre = { x: 64, y: 48 };
    // 12 * cos 30 across and 12 * sin 30 up divided by aspectY 1.4, where
    // the uncorrected rule would sample along the stored row.
    const point = p.call("lensSamplePoint", vp, centre, 24, 0, 2) as { x: number; y: number };
    expect(Math.abs(point.x - 74.392304845413264)).toBeLessThanOrEqual(1e-9);
    expect(Math.abs(point.y - 43.714285714285715)).toBeLessThanOrEqual(1e-9);
    expect(cellOf(point)).toEqual({ column: 74, row: 43 });
  });
  it("samples the rotated lung read at 30 degrees, where every wrong mapping reads another cell", () => {
    const p = harness();
    const vp = fixture(30);
    const centre = { x: 64, y: 48 };
    // CSS offset (-12.75, -23.75) at factor 2: the half offset (-6.375,
    // -11.875) rotated by -30 degrees lands 11.458411949125796 across and
    // 7.09655166994021 down, and the vertical step is then divided by
    // aspectY 1.4 (PS3.3 10.7.1.3), the image point (52.5415880508742,
    // 42.931034521471275), stored cell (52, 42) inside the left lung at
    // -800 HU, grey 0 (PS3.3 C.11.2.1.2.1, src/synthetic.rs sample_hu).
    // The browser suite reads this point off the disc, where every wrong
    // mapping reads a cell and a byte other than the lung's 0: without the
    // rotation the sample lands at (57.625, 39.518), stored cell (57, 39),
    // whose squared distance 7 squared plus 9 squared = 130 from the ring
    // centre sits in the 36 to 144 band, so the ring at 700 HU and grey
    // 255, with the reversed sign at (64, 38) on the ring at 255 too, and
    // without the aspect correction at (52, 40) in the body at 128.
    const point = p.call("lensSamplePoint", vp, centre, -12.75, -23.75, 2) as { x: number; y: number };
    expect(Math.abs(point.x - 52.5415880508742)).toBeLessThanOrEqual(1e-9);
    expect(Math.abs(point.y - 42.931034521471275)).toBeLessThanOrEqual(1e-9);
    expect(cellOf(point)).toEqual({ column: 52, row: 42 });
  });
  it("samples the anisotropic vertical offset through aspectY at scale 1", () => {
    const p = harness();
    const vp = fixture();
    const centre = { x: 64, y: 48 };
    // The anisotropic row: a vertical lens CSS offset +33.6 samples row 60
    // (33.6 / (1 * 1.4 * 2) = 12 image rows), the ring's edge at column 64
    // row 60, distance 144 inside the ring band, 700 HU, grey 255. The
    // aspect-uncorrected rule would land at row 64.8, citing PS3.3 10.7.1.3
    // for the spacing order.
    const vertical = p.call("lensSamplePoint", vp, centre, 0, 33.6, 2) as { x: number; y: number };
    expect(vertical.x).toBeCloseTo(64, 9);
    expect(Math.abs(vertical.y - 60)).toBeLessThanOrEqual(1e-9);
    expect(cellOf(vertical)).toEqual({ column: 64, row: 60 });
  });
});

describe("F283 actual lensFactor validation", () => {
  it("admits exactly the eight listed values and refuses any other with the value named", () => {
    const p = harness();
    for (const factor of [1.5, 2, 2.5, 3, 3.5, 4, 4.5, 5]) {
      status.textContent = "";
      expect(p.call("lensFactor", factor)).toBe(factor);
      expect(status.textContent).toBe("");
    }
    status.textContent = "";
    expect(p.call("lensFactor", 1.7)).toBeNull();
    expect(status.textContent).toContain("1.7");
    // The <select> hands the function a string.
    status.textContent = "";
    expect(p.call("lensFactor", "2")).toBe(2);
    status.textContent = "";
    expect(p.call("lensFactor", "0.5")).toBeNull();
    expect(status.textContent).toContain("0.5");
  });
});
