/** Actual inline page spline gesture in a CPU sandbox. No browser proof. */
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { describe, expect, it, vi } from "vitest";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const source = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", source, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration).map(node => [node.name?.text, node.getText(parsed)]));

const BSPLINE_REFUSAL = "The B-spline refuses control point add and delete.";
const SPLINE_LIBRARY = "The spline control points need the library build. Run npm run build -w @ocelli/core in the repository, then start the viewer again.";

/** The nearest control point or evaluated-ring vertex within the distance, else -1. */
function nearestIndex(points: { x: number; y: number }[], point: { x: number; y: number }, distance: number): number {
  let best = -1, bestDistance = Infinity;
  points.forEach((candidate, index) => {
    const d = Math.max(Math.abs(candidate.x - point.x), Math.abs(candidate.y - point.y));
    if (d <= distance && d < bestDistance) { best = index; bestDistance = d; }
  });
  return best;
}

function harness(notes: Record<string, unknown>[], click: { x: number; y: number }, gesture: { shiftKey?: boolean; ctrlKey?: boolean }, library: unknown = { nearestControlPointIndex: nearestIndex }) {
  const status = { textContent: "" };
  const context = createContext({
    Error, Number, Math, Array, Map, Infinity,
    status,
    notes: new Map([["k", notes]]),
    noteKey: () => "k",
    displayedImage: () => ({ file: {} }),
    imagePoint: (_vp: unknown, event: { x: number; y: number }) => ({ x: event.x, y: event.y }),
    loadLibrary: vi.fn(async () => library),
    flatToPoints: null as unknown as () => { x: number; y: number }[],
    markStudyChanged: vi.fn(),
    renderInkAll: vi.fn(),
    remeasure: vi.fn(),
    paintMarks: vi.fn()
  });
  for (const node of parsed.statements) {
    if (ts.isVariableStatement(node) && node.declarationList.declarations.some(d => ts.isIdentifier(d.name)
      && d.name.text === "SPLINE_LIBRARY")) runInContext(node.getText(parsed), context);
  }
  for (const name of ["flatToPoints", "splineGesture"]) {
    const text = functions.get(name);
    if (!text) throw new Error("missing actual page function " + name);
    runInContext(text, context);
  }
  const call = runInContext("splineGesture", context) as
    (vp: unknown, event: unknown) => Promise<void>;
  return { status, call: () => call({ scale: 1 }, { x: click.x, y: click.y, ...gesture }) };
}

const bspline = { type: "spline", splineType: "bspline", points: [{ x: 100, y: 100 }, { x: 110, y: 100 }, { x: 120, y: 100 }, { x: 130, y: 100 }] };
const catmull = { type: "spline", splineType: "catmullrom", points: [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 20, y: 0 }, { x: 30, y: 0 }] };

describe("F263 actual spline control point gesture", () => {
  it("accepts a delete on the Catmull-Rom beside an earlier B-spline on the image", async () => {
    // Review D4. The refusal is judged per spline, so the earlier
    // B-spline must not refuse an edit of the later Catmull-Rom.
    const catmullNote = { ...catmull, points: catmull.points.map(p => ({ ...p })) };
    const run = harness([bspline, catmullNote], { x: 20, y: 0 }, { ctrlKey: true });
    await run.call();
    expect(run.status.textContent).toBe("");
    expect(catmullNote.points.map(p => ({ x: p.x, y: p.y }))).toEqual([{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 30, y: 0 }]);
  });

  it("accepts an add on the Catmull-Rom beside an earlier B-spline on the image", async () => {
    // The add targets the evaluated ring, 21 vertices per control
    // segment, so a click on the ring inserts after the joined segment.
    const ring = Array.from({ length: 21 }, () => [50, 50]).flat();
    const catmullNote = { ...catmull, points: catmull.points.map(p => ({ ...p })), result: { ring } };
    const run = harness([bspline, catmullNote], { x: 50, y: 50 }, { shiftKey: true });
    await run.call();
    expect(run.status.textContent).toBe("");
    expect(catmullNote.points).toHaveLength(5);
    expect(catmullNote.points[1]).toEqual({ x: 50, y: 50 });
  });

  it("still refuses an edit that targets the B-spline itself", async () => {
    const bsplineNote = { ...bspline, points: bspline.points.map(p => ({ ...p })) };
    const catmullNote = { ...catmull, points: catmull.points.map(p => ({ ...p })) };
    const run = harness([bsplineNote, catmullNote], { x: 120, y: 100 }, { ctrlKey: true });
    await run.call();
    expect(run.status.textContent).toBe(BSPLINE_REFUSAL);
    expect(bsplineNote.points).toHaveLength(4);
    expect(catmullNote.points).toHaveLength(4);
  });

  it("still refuses an add that targets the B-spline's control polygon", async () => {
    const bsplineNote = { ...bspline, points: bspline.points.map(p => ({ ...p })) };
    const run = harness([bsplineNote], { x: 110, y: 100 }, { shiftKey: true });
    await run.call();
    expect(run.status.textContent).toBe(BSPLINE_REFUSAL);
    expect(bsplineNote.points).toHaveLength(4);
  });

  it("shows the spline's own library sentence, never the ETDRS grid's", async () => {
    // Review S2. The library-missing refusal names the spline control.
    const run = harness([{ ...catmull, points: catmull.points.map(p => ({ ...p })) }], { x: 20, y: 0 }, { ctrlKey: true }, null);
    await run.call();
    expect(run.status.textContent).toBe(SPLINE_LIBRARY);
  });
});
