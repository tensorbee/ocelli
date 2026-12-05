/**
 * The F-252 slice E1 page halves that are pure functions: the plane canvas
 * box's inverse mapping `volumePlaneClient`, the cursor reply's stamp rule
 * `cursorStampHolds`, the staged stack position's inverse lookup
 * `volumeStackInstance`, the two final follow-refusal sentences in
 * `cursorRefusalWords`, and the source and target eligibility rules in
 * `cursorSourceKind` and `cursorTargetKind`. The harness is
 * page-volume.test.ts's: actual inline page functions, extracted and run in
 * a context with injected globals. The exchange lifecycle is browser
 * evidence and belongs to cursor.mjs, slice E1.
 *
 * The expected values are hand-computed before the implementation was
 * written. `volumePlaneClient` is the exact inverse of `volumeProbePixel`'s
 * box mapping, `Math.floor((clientX - rect.left) / rect.width *
 * facts.width)`, over the same plane canvas box and the same facts extent,
 * with no floor because the worker reply carries the page pixel. The page
 * pixel convention is the one `ImagePoint` states and PS3.3 C.7.6.2.1-1's
 * pixel-centre rule puts in the display: a pixel's centre sits at index +
 * 0.5, so a page point of column c + 0.5 maps to the client position of
 * that column's box centre. `volumeStackInstance` inverts
 * `volumeStagedPosition`'s lookup in `volumeStagePlan`'s dense staged
 * ranking, where images the volume route cannot stage hold no position.
 * Every number here is synthetic.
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
  const context = createContext({ Error, Number, Map, Set, Array, Object, Promise, JSON, Math, Boolean, String, isNaN, parseInt, parseFloat, ...globals });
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

describe("F252 slice E1 page halves", () => {
  it("maps a plane page pixel back to the client through the canvas box, the probe mapping's exact inverse", () => {
    const p = page(["volumePlaneClient"]);
    // facts 4 columns by 3 rows, the plane canvas box at left 10, top 5,
    // 80 by 30 client pixels. A page x of 1.5 sits 1.5 / 4 of the way
    // across the box: 10 + 1.5 / 4 * 80 = 40. A page y of 2.5 sits
    // 2.5 / 3 of the way down it: 5 + 2.5 / 3 * 30 = 30. Reading the probe
    // mapping back at client 40 gives (40 - 10) / 80 * 4 = 1.5, so the two
    // are inverses.
    const rect = { left: 10, top: 5, width: 80, height: 30 };
    const facts = { width: 4, height: 3 };
    expect(p.call("volumePlaneClient", facts, rect, 1.5, 2.5)).toEqual({ x: 40, y: 30 });
    // The box origin is the page point 0, 0: 10 + 0 = 10, 5 + 0 = 5.
    expect(p.call("volumePlaneClient", facts, rect, 0, 0)).toEqual({ x: 10, y: 5 });
    // The far extent edge maps to the box's far edge: 10 + 4 / 4 * 80 = 90,
    // 5 + 3 / 3 * 30 = 35.
    expect(p.call("volumePlaneClient", facts, rect, 4, 3)).toEqual({ x: 90, y: 35 });
    // No facts, no box, or a zero side answers null, the probe's own guard.
    expect(p.call("volumePlaneClient", null, rect, 1.5, 2.5)).toBeNull();
    expect(p.call("volumePlaneClient", facts, null, 1.5, 2.5)).toBeNull();
    expect(p.call("volumePlaneClient", { width: 4, height: 0 }, rect, 1.5, 2.5)).toBeNull();
    expect(p.call("volumePlaneClient", facts, { left: 10, top: 5, width: 0, height: 30 }, 1.5, 2.5)).toBeNull();
  });

  it("applies an MPR answer only while its echoed stamp, mode and index, matches the shown stamp", () => {
    const p = page(["cursorStampHolds"]);
    const vp = { mprShownStamp: { mode: 2, index: 7 } };
    expect(p.call("cursorStampHolds", { mode: 2, index: 7 }, vp)).toBe(true);
    expect(p.call("cursorStampHolds", { mode: 2, index: 8 }, vp)).toBe(false);
    expect(p.call("cursorStampHolds", { mode: 1, index: 7 }, vp)).toBe(false);
    expect(p.call("cursorStampHolds", { mode: 2, index: 7 }, { mprShownStamp: null })).toBe(false);
  });

  it("finds the series image holding one staged stack position by lookup, the staged position's inverse", () => {
    const p = page(["volumeStackInstance", "volumeStagePlan"]);
    // volumeStagePlan ranks the drawable images densely and skips the one
    // the volume route cannot stage, so the plan is instance 0 at stack 0,
    // instance 2 at stack 1, instance 3 at stack 2. The inverse answers the
    // instance, never arithmetic on the position.
    const series = { images: [{ name: "a" }, { video: true }, { name: "b" }, { name: "c" }] };
    expect(p.call("volumeStackInstance", series, 0)).toBe(0);
    expect(p.call("volumeStackInstance", series, 1)).toBe(2);
    expect(p.call("volumeStackInstance", series, 2)).toBe(3);
    expect(p.call("volumeStackInstance", series, 3)).toBeNull();
    expect(p.call("volumeStackInstance", null, 0)).toBeNull();
    expect(p.call("volumeStackInstance", { images: [] }, 0)).toBeNull();
  });

  it("names the two follow refusals in the plan's final words, and nothing else", () => {
    const p = page(["cursorRefusalWords", "CURSOR_OBLIQUE_WORDS", "CURSOR_EDGE_WORDS"]);
    expect(p.call("cursorRefusalWords", "oblique-fixed-centre")).toBe("This oblique plane does not follow the cursor yet.");
    expect(p.call("cursorRefusalWords", "edge")).toBe("The cursor is beyond this volume.");
    expect(p.call("cursorRefusalWords", "moved")).toBe("");
    expect(p.call("cursorRefusalWords", "kept")).toBe("");
    expect(p.call("cursorRefusalWords", undefined)).toBe("");
  });

  it("takes a source only from a shown local cell that draws something, or an MPR cell with a residency", () => {
    const p = page(["cursorSourceKind"], {
      cellShown: () => true,
      remoteOwns: () => false,
      mprCell: (vp: { mprMode?: string | null }) => Boolean(vp.mprMode),
      displayedImage: (vp: { image?: unknown }) => vp.image ?? null,
    });
    expect(p.call("cursorSourceKind", { cell: 0, image: { seriesKey: "k" } })).toBe("stack");
    expect(p.call("cursorSourceKind", { cell: 0, image: null })).toBeNull();
    expect(p.call("cursorSourceKind", { cell: 0, image: {}, tileMode: true })).toBeNull();
    expect(p.call("cursorSourceKind", { cell: 0, image: {}, signalDisplayed: true })).toBeNull();
    expect(p.call("cursorSourceKind", { cell: 0, image: {}, mprMode: "axial", mprResidency: 3, mprFacts: { width: 4, height: 3 } })).toBe("mpr");
    expect(p.call("cursorSourceKind", { cell: 0, image: {}, mprMode: "axial", mprResidency: 0, mprFacts: null })).toBeNull();
    expect(p.call("cursorSourceKind", null)).toBeNull();
  });

  it("names a target every shown cell other than the source that can take the point, and no other", () => {
    const p = page(["cursorTargetKind"], {
      cellShown: (vp: { cell: number }) => vp.cell < 2,
      remoteOwns: (vp: { remote?: boolean }) => Boolean(vp.remote),
      mprCell: (vp: { mprMode?: string | null }) => Boolean(vp.mprMode),
      displayedImage: (vp: { image?: unknown }) => vp.image ?? null,
      seriesByKey: new Map([["k", { images: [{}, {}, {}] }], ["wide", { images: [{}, {}, {}, {}] }]]),
      FRAME_LIST_CAP: 3,
    });
    expect(p.call("cursorTargetKind", { cell: 1, image: { seriesKey: "k" } }, 0)).toBe("stack");
    expect(p.call("cursorTargetKind", { cell: 0, image: { seriesKey: "k" } }, 0)).toBeNull();
    expect(p.call("cursorTargetKind", { cell: 3, image: { seriesKey: "k" } }, 0)).toBeNull();
    expect(p.call("cursorTargetKind", { cell: 1, image: { seriesKey: "k" }, remote: true }, 0)).toBeNull();
    expect(p.call("cursorTargetKind", { cell: 1, image: { seriesKey: "k" }, signalDisplayed: true }, 0)).toBeNull();
    expect(p.call("cursorTargetKind", { cell: 1, image: { seriesKey: "k" }, tileMode: true }, 0)).toBeNull();
    // The target series past the cap the process lists is not named, the
    // route refusing a target line past the same cap whole.
    expect(p.call("cursorTargetKind", { cell: 1, image: { seriesKey: "wide" } }, 0)).toBeNull();
    expect(p.call("cursorTargetKind", { cell: 1, image: null }, 0)).toBeNull();
    expect(p.call("cursorTargetKind", { cell: 1, mprMode: "axial", mprResidency: 5, mprFacts: { width: 4, height: 3 } }, 0)).toBe("mpr");
    expect(p.call("cursorTargetKind", { cell: 1, mprMode: "axial", mprResidency: 0, mprFacts: null }, 0)).toBeNull();
    expect(p.call("cursorTargetKind", null, 0)).toBeNull();
  });

  it("builds the /cursor body in one place, the head line then one target line per stack target", () => {
    // The real linkList caches the series' " uid token" run, so the fake
    // returns the same shape: one space, the frame UID and the plane token
    // per image, here two images and one.
    const p = page(["cursorBody"], { linkList: (series: { list?: string }) => series.list ?? "" });
    // The head line stands alone when no stack target is named.
    expect(p.call("cursorBody", "source 0 2.25.1 1 3.5 4.5", [])).toBe("source 0 2.25.1 1 3.5 4.5");
    // One line per target, the cell, the shown index and the cached list,
    // whose own leading space separates the index from the first UID:
    // "target 1 2 2.25.7 1 2.25.8 1" and "target 3 0 2.25.9 1".
    const targets = [
      { vp: { cell: 1 }, shown: 2, series: { list: " 2.25.7 1 2.25.8 1" } },
      { vp: { cell: 3 }, shown: 0, series: { list: " 2.25.9 1" } },
    ];
    expect(p.call("cursorBody", "point 2.25.5 1 2 3", targets))
      .toBe("point 2.25.5 1 2 3\ntarget 1 2 2.25.7 1 2.25.8 1\ntarget 3 0 2.25.9 1");
  });
});
