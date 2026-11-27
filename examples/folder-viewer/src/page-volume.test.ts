/**
 * The F-203 slice D page halves that are pure functions: the wire mappings,
 * the staged stack positions, the probe's client mapping and the entry
 * refusals. The harness is page-region.test.ts's: actual inline page
 * functions, extracted and run in a context with injected globals. The
 * imperative worker lifecycle is browser evidence and belongs to the mpr.mjs
 * case, slice E.
 *
 * The expected values are transcribed from the approved contracts before the
 * implementation was written: the plane modes 0 acquired, 1 axial, 2
 * sagittal, 3 coronal, 4 oblique and the window function wire codes 0
 * LINEAR, 1 LINEAR_EXACT, 2 SIGMOID of `crates/ocelli-wasm/src/volume.rs`'s
 * export docs, the 44-byte facts record's fields the volume worker's facts
 * reply parses, and the stack order the page already sorts by Instance
 * Number, then file name, then frame (the lead ruling after slice C2b
 * review pass 2). Every number here is synthetic.
 */

import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { describe, expect, it } from "vitest";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const source = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", source, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration).map(node => [node.name?.text, node.getText(parsed)]));
const declarations = parsed.statements.filter(ts.isVariableStatement).flatMap(node => Array.from(node.declarationList.declarations));
const constants = new Map(declarations
  .filter(node => ts.isVariableDeclaration(node))
  .map(node => [node.name.getText(parsed), node.getText(parsed)]));

function page(names: string[], globals: Record<string, unknown> = {}) {
  const context = createContext({ Error, Number, Map, Set, ...globals });
  for (const [name, text] of constants) {
    if (names.includes(name) && name.startsWith("VOLUME_")) runInContext(text, context);
  }
  for (const name of names) {
    if (!name.startsWith("VOLUME_")) {
      const text = functions.get(name) ?? constants.get(name);
      if (!text) throw new Error("missing actual page function " + name);
      runInContext(text, context);
    }
  }
  return { context, call(name: string, ...args: unknown[]): unknown {
    const fn = runInContext(name, context) as (...args: unknown[]) => unknown;
    return fn(...args);
  } };
}

describe("F203 slice D page halves", () => {
  it("maps the five plane modes to the worker's wire codes", () => {
    const p = page(["volumeModeWire"]);
    expect(p.call("volumeModeWire", "acquired")).toBe(0);
    expect(p.call("volumeModeWire", "axial")).toBe(1);
    expect(p.call("volumeModeWire", "sagittal")).toBe(2);
    expect(p.call("volumeModeWire", "coronal")).toBe(3);
    expect(p.call("volumeModeWire", "oblique")).toBe(4);
    expect(p.call("volumeModeWire", "stack")).toBeNull();
    expect(p.call("volumeModeWire", null)).toBeNull();
  });

  it("maps the page's window function tokens to the wire codes, defaulting LINEAR", () => {
    const p = page(["volumeWindowFnWire"]);
    expect(p.call("volumeWindowFnWire", "LINEAR")).toBe(0);
    expect(p.call("volumeWindowFnWire", "LINEAR_EXACT")).toBe(1);
    expect(p.call("volumeWindowFnWire", "SIGMOID")).toBe(2);
    expect(p.call("volumeWindowFnWire", "")).toBe(0);
    expect(p.call("volumeWindowFnWire", undefined)).toBe(0);
  });

  it("derives the plane's display aspect from the facts' millimetre steps", () => {
    const p = page(["volumeAspect", "SQUARE_ASPECT"]);
    expect(p.call("volumeAspect", { columnMm: 1.6, rowMm: 0.8 })).toEqual({ x: 2, y: 1 });
    expect(p.call("volumeAspect", { columnMm: 0.8, rowMm: 0.8 })).toEqual({ x: 1, y: 1 });
    expect(p.call("volumeAspect", { columnMm: 0, rowMm: 0.8 })).toEqual({ x: 1, y: 1 });
    expect(p.call("volumeAspect", null)).toEqual({ x: 1, y: 1 });
  });

  it("stages each non-video slice at its position in the page's stack order", () => {
    const p = page(["volumeStagePlan"]);
    const dicom = { video: null };
    const video = { video: { source: null } };
    const plain = [{ file: "a" }, { file: "b" }, { file: "c" }];
    expect(p.call("volumeStagePlan", { images: plain })).toEqual([
      { instance: 0, stack: 0 },
      { instance: 1, stack: 1 },
      { instance: 2, stack: 2 },
    ]);
    // A video frame is no volume slice: it keeps its stack-order position
    // unused, and the drawable slices carry their own positions.
    expect(p.call("volumeStagePlan", { images: [video, dicom, dicom] })).toEqual([
      { instance: 1, stack: 1 },
      { instance: 2, stack: 2 },
    ]);
    expect(p.call("volumeStagePlan", { images: [] })).toEqual([]);
  });

  it("maps the pointer's client position onto the plane's pixel grid", () => {
    const p = page(["volumeProbePixel"]);
    const facts = { width: 4, height: 3 };
    const rect = { left: 10, top: 20, width: 8, height: 6 };
    expect(p.call("volumeProbePixel", facts, rect, 10, 20)).toEqual({ column: 0, row: 0 });
    expect(p.call("volumeProbePixel", facts, rect, 14, 23)).toEqual({ column: 2, row: 1 });
    expect(p.call("volumeProbePixel", facts, rect, 18, 26)).toEqual({ column: 3, row: 2 });
    // Outside the canvas clamps to the plane's edge pixels.
    expect(p.call("volumeProbePixel", facts, rect, 0, 0)).toEqual({ column: 0, row: 0 });
    expect(p.call("volumeProbePixel", facts, rect, 99, 99)).toEqual({ column: 3, row: 2 });
    expect(p.call("volumeProbePixel", null, rect, 1, 1)).toBeNull();
  });

  it("refuses the MPR entry on a remote-owned cell before anything loads", () => {
    const p = page(["volumeEntryRefusal"]);
    const remote = { remoteDisplayed: true, mprMode: null, seriesKey: "s1" };
    expect(p.call("volumeEntryRefusal", remote)).toBe(
      "MPR is not available for a DICOMweb series yet.",
    );
    const empty = { remoteDisplayed: false, mprMode: null, seriesKey: "" };
    expect(p.call("volumeEntryRefusal", empty)).toBe(
      "Open a series in the cell before entering an MPR mode.",
    );
    const local = { remoteDisplayed: false, mprMode: null, seriesKey: "s1" };
    expect(p.call("volumeEntryRefusal", local)).toBeNull();
  });

  it("builds the window message from the page's window and the cell's invert", () => {
    const p = page(["volumeWindowMessage", "volumeWindowFnWire"]);
    const vp = { invert: false };
    expect(p.call("volumeWindowMessage", vp, { center: -823, width: 4, fn: "LINEAR" })).toEqual({
      centre: -823, width: 4, invert: 0, windowFn: 0,
    });
    expect(p.call("volumeWindowMessage", vp, { center: 40, width: 400, fn: "LINEAR_EXACT" })).toEqual({
      centre: 40, width: 400, invert: 0, windowFn: 1,
    });
    expect(p.call("volumeWindowMessage", { invert: true }, { center: 40, width: 400, fn: "SIGMOID" })).toEqual({
      centre: 40, width: 400, invert: 1, windowFn: 2,
    });
  });

  it("sends the plane message's fields from the cell's mode and still index", () => {
    const p = page(["volumePlaneFields", "volumeModeWire"]);
    expect(p.call("volumePlaneFields", { mprMode: "axial", mprIndex: 2 })).toEqual({
      mode: 1, index: 2, horizontal: 0, vertical: 0,
    });
    expect(p.call("volumePlaneFields", { mprMode: "acquired", mprIndex: 5 })).toEqual({
      mode: 0, index: 5, horizontal: 0, vertical: 0,
    });
    expect(p.call("volumePlaneFields", { mprMode: "oblique", mprIndex: 0, mprHorizontal: 30, mprVertical: -15 })).toEqual({
      mode: 4, index: 0, horizontal: 30, vertical: -15,
    });
    expect(p.call("volumePlaneFields", { mprMode: null })).toBeNull();
  });
});
