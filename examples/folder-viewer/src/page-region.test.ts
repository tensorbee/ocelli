/** Actual inline page functions. CPU protocol controls, not browser acceptance. */
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { describe, expect, it, vi } from "vitest";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const source = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", source, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration).map(node => [node.name?.text, node.getText(parsed)]));
const constants = parsed.statements.filter(ts.isVariableStatement).flatMap(node => Array.from(node.declarationList.declarations));
const NO_WINDOW = "This image has no window to set.";

function page(names: string[], globals: Record<string, unknown>) {
  const context = createContext({ Error, Number, Map, Set, NO_WINDOW, ...globals });
  for (const name of names) {
    const text = functions.get(name);
    if (!text) throw new Error("missing actual page function " + name);
    runInContext(text, context);
  }
  return { context, call(name: string, ...args: unknown[]): unknown {
    const fn = runInContext(name, context) as (...args: unknown[]) => unknown;
    return fn(...args);
  } };
}
function fixture(monochrome: boolean, colour: boolean) {
  const image = { info: { monochrome, colour } };
  const owner = { cell: 1, windowChoice: 2, loadToken: 7, viewIndex: 0 };
  const choose = vi.fn(async () => {});
  const fetch = vi.fn(async () => ({ min: 18.596, max: 117.65, count: 4 }));
  const derive = vi.fn(() => ({ centre: 68.123, width: 99.054 }));
  const load = vi.fn(async () => ({ windowRegion: derive }));
  const notice = vi.fn();
  // F-280. A choice that ends without a commit re-issues the draw the
  // render yielded to, so every refusal return calls honourOwedDraw.
  const owed = vi.fn();
  // F-202. The composed page refuses the region on a cell a remote frame
  // owns. The fixture's cell is local unless a case marks it remote.
  const remote = new Set<number>();
  const p = page(["applyRegion", "mprCell"], {
    activeCell: 1,
    remoteOwns: (vp: { cell: number }) => remote.has(vp.cell),
    honourOwedDraw: owed,
    currentImage: () => image,
    displayedImage: () => image,
    loadLibrary: load,
    fetchRegion: fetch,
    chooseWindow: choose,
    knownFunction: (value: string) => value,
    dragWindow: () => ({ fn: "LINEAR" }),
    setWindowNotice: notice,
    SENTENCE: { "tool-wlregion": "region library unavailable" },
    ONE_VALUE: "one value",
  });
  return { ...p, owner, image, origin: { image, loadToken: owner.loadToken }, choose, fetch, derive, load, notice, owed, remote };
}
const a = { x: 0.5, y: 0.5 };
const b = { x: 2.5, y: 2.5 };

describe("F279 actual region-window page route", () => {
  it.each([[false, true], [true, false]])("routes each drawable kind through the same extent and commit path", async (monochrome, colour) => {
    const p = fixture(monochrome, colour);
    await p.call("applyRegion", p.owner, a, b, p.origin);
    expect(p.fetch).toHaveBeenCalledExactlyOnceWith(p.image, [0.5, 0.5, 2.5, 2.5]);
    expect(p.derive).toHaveBeenCalledExactlyOnceWith([18.596, 117.65]);
    // S48 whole-sprint review, D3. The region setter hands its gesture-time
    // active-cell capture to the entry point as an option, so the linked
    // copy survives a focus change during the /region round trip.
    expect(p.choose).toHaveBeenCalledExactlyOnceWith(p.owner, { override: { center: 68.123, width: 99.054, fn: "LINEAR", from: "region" } }, { wasActive: true });
    expect(p.owner.windowChoice).toBe(3);
  });
  it("refuses a remote-owned cell before any notice, choice bump, library load or request", async () => {
    // F-202 D1: the local window never reaches a cell a remote frame owns.
    const p = fixture(true, false);
    p.remote.add(p.owner.cell);
    await p.call("applyRegion", p.owner, a, b, p.origin);
    expect(p.notice).not.toHaveBeenCalled();
    expect(p.owner.windowChoice).toBe(2);
    expect(p.load).not.toHaveBeenCalled();
    expect(p.fetch).not.toHaveBeenCalled();
    expect(p.choose).not.toHaveBeenCalled();
  });
  it("names an undrawable image before any choice bump, library load or request", async () => {
    const p = fixture(false, false);
    const oldImage = { info: { monochrome: true, colour: false } };
    p.context.displayedImage = () => oldImage;
    p.origin.image = oldImage;
    await p.call("applyRegion", p.owner, a, b, p.origin);
    expect(p.notice).toHaveBeenCalledExactlyOnceWith(NO_WINDOW);
    expect(p.owner.windowChoice).toBe(2);
    expect(p.load).not.toHaveBeenCalled();
    expect(p.fetch).not.toHaveBeenCalled();
    expect(p.choose).not.toHaveBeenCalled();
  });
  it("keeps a missing image silent without changing ownership", async () => {
    const p = fixture(false, false);
    p.context.currentImage = () => null;
    await p.call("applyRegion", p.owner, a, b, p.origin);
    expect(p.notice).not.toHaveBeenCalled();
    expect(p.owner.windowChoice).toBe(2);
    expect(p.load).not.toHaveBeenCalled();
  });
  it("discards a drawable pending selection while another image is still painted", async () => {
    const p = fixture(true, false);
    p.context.displayedImage = () => ({ info: { monochrome: true, colour: false } });
    await p.call("applyRegion", p.owner, a, b, p.origin);
    expect(p.owner.windowChoice).toBe(2);
    expect(p.load).not.toHaveBeenCalled();
    expect(p.fetch).not.toHaveBeenCalled();
    expect(p.choose).not.toHaveBeenCalled();
  });
  it("discards coordinates captured before a different image published", async () => {
    const p = fixture(true, false);
    const oldImage = { info: { monochrome: true, colour: false } };
    await p.call("applyRegion", p.owner, a, b, { image: oldImage, loadToken: 6 });
    expect(p.owner.windowChoice).toBe(2);
    expect(p.load).not.toHaveBeenCalled();
    expect(p.fetch).not.toHaveBeenCalled();
    expect(p.choose).not.toHaveBeenCalled();
  });
  it("discards a gesture after a new load of the same image object", async () => {
    const p = fixture(true, false);
    p.owner.loadToken += 1;
    await p.call("applyRegion", p.owner, a, b, p.origin);
    expect(p.owner.windowChoice).toBe(2);
    expect(p.load).not.toHaveBeenCalled();
    expect(p.fetch).not.toHaveBeenCalled();
    expect(p.choose).not.toHaveBeenCalled();
  });
  it("keeps a current missing-library notice as a positive control", async () => {
    const p = fixture(true, false);
    p.context.loadLibrary = async () => null;
    await p.call("applyRegion", p.owner, a, b, p.origin);
    expect(p.notice).toHaveBeenCalledExactlyOnceWith("region library unavailable");
    expect(p.fetch).not.toHaveBeenCalled();
    expect(p.choose).not.toHaveBeenCalled();
    // The refusal is an ending without a commit, so the owed draw is re-issued.
    expect(p.owed).toHaveBeenCalledExactlyOnceWith(p.owner);
  });
  it.each([true, false])("does not publish a stale library result (available=%s)", async (available) => {
    const p = fixture(true, false);
    let release: (core: { windowRegion: typeof p.derive } | null) => void = () => {};
    const loading = new Promise<{ windowRegion: typeof p.derive } | null>(resolve => { release = resolve; });
    let admit: () => void = () => {};
    const admitted = new Promise<void>(resolve => { admit = resolve; });
    p.context.loadLibrary = async () => { admit(); return loading; };
    const work = p.call("applyRegion", p.owner, a, b, p.origin);
    expect(await Promise.race([admitted.then(() => true), Promise.resolve(work).then(() => false)])).toBe(true);
    p.owner.loadToken += 1;
    release(available ? { windowRegion: p.derive } : null);
    await work;
    expect(p.fetch).not.toHaveBeenCalled();
    expect(p.derive).not.toHaveBeenCalled();
    expect(p.choose).not.toHaveBeenCalled();
    expect(p.notice).not.toHaveBeenCalled();
  });
  it("does not commit a held colour extent after a newer choice", async () => {
    const p = fixture(false, true);
    let release: (extent: { min: number; max: number; count: number }) => void = () => {};
    const held = new Promise<{ min: number; max: number; count: number }>(resolve => { release = resolve; });
    let admit: () => void = () => {};
    const admitted = new Promise<void>(resolve => { admit = resolve; });
    p.fetch.mockImplementation(async () => { admit(); return held; });
    const work = p.call("applyRegion", p.owner, a, b, p.origin);
    const requested = await Promise.race([
      admitted.then(() => true),
      Promise.resolve(work).then(() => false),
    ]);
    expect(requested).toBe(true);
    expect(p.fetch).toHaveBeenCalledOnce();
    p.owner.windowChoice += 1;
    release({ min: 18.596, max: 117.65, count: 4 });
    await work;
    expect(p.derive).not.toHaveBeenCalled();
    expect(p.choose).not.toHaveBeenCalled();
  });
  it("declares the pinned no-window sentence once for shared use", () => {
    const declarations = constants.filter(node => node.name.getText(parsed) === "NO_WINDOW");
    expect(declarations).toHaveLength(1);
    expect(declarations[0]?.initializer?.getText(parsed)).toBe(JSON.stringify(NO_WINDOW));
  });
});

describe("F279 actual linked region label", () => {
  // F-280 routes the copy through the one window-change entry point, so the
  // case observes the per-target choices the copy builds, with the entry
  // point call spied, the way the plan's AC18 rewrite of F-274's pins reads
  // the routed shape.
  it.each([[true, false], [false, true]])("keeps the source region word and marks the linked numeric copy manual", (monochrome, colour) => {
    const source = { cell: 1, image: { info: { monochrome, colour } }, overrideWindow: { center: -380, width: 840, fn: "LINEAR", from: "region" }, activePreset: null };
    const target = { image: { info: { monochrome, colour } }, overrideWindow: null, activePreset: null, windowIndex: 0, windowChoice: 3, draftWindow: {}, viewIndex: 0, invert: true };
    // N1 of review pass 5, amended by review pass 6. A mismatched-kind
    // target sits in the same sandbox, but chooseWindow is a stub here, so
    // no field of the mismatched record can move and no assertion about it
    // could fail. The exactly-once call on the matched target alone is the
    // proof of the kind skip.
    const mismatched = { image: { info: { monochrome: colour, colour: monochrome } }, overrideWindow: { center: 5, width: 10, fn: "LINEAR", from: "manual" }, activePreset: "bone", windowIndex: 2, windowChoice: 4, draftWindow: null, viewIndex: 3, invert: false };
    const choose = vi.fn();
    const p = page(["copyWindow"], {
      // F-202. Neither cell is remote-owned in this case.
      remoteOwns: () => false,
      links: { window: true }, activeCell: 1, currentImage: (vp: { image: unknown }) => vp.image,
      drawable: (info: { monochrome: boolean; colour: boolean }) => info.monochrome || info.colour,
      shownViewports: () => [source, target, mismatched],
      chooseWindow: choose,
    });
    p.call("copyWindow", source);
    expect(choose).toHaveBeenCalledExactlyOnceWith(
      target,
      { override: { center: -380, width: 840, fn: "LINEAR", from: "manual" } },
      { propagate: false },
    );
    expect(source.overrideWindow.from).toBe("region");
    expect(target.invert).toBe(true);
  });
});
