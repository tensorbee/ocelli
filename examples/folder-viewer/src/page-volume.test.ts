/**
 * The F-203 slice D page halves that are pure functions: the wire mappings,
 * the staged stack positions, the probe's client mapping and the entry
 * refusals, plus the fix round 1 halves: the still axis extents and the
 * entry start (D8), the applied window's adoption (D9), the CSS-plus-ratio
 * extent (D3), the plane's own edge letters and corner window (D4), the
 * pointer-down refusal (D5), the histogram refusal on entry (D6), the link
 * target refusal (D7), the staged-once record and the not-staged re-stage
 * (S1, D1), and the trap's respawn on next use (S4). The harness is
 * page-region.test.ts's: actual inline page functions, extracted and run in
 * a context with injected globals. The imperative worker lifecycle is
 * browser evidence and belongs to the mpr.mjs case, slice E.
 *
 * The expected values are transcribed from the approved contracts and the
 * lead rulings after slice D review pass 1 before the implementation was
 * written: the plane modes 0 acquired, 1 axial, 2 sagittal, 3 coronal, 4
 * oblique and the window function wire codes 0 LINEAR, 1 LINEAR_EXACT, 2
 * SIGMOID of `crates/ocelli-wasm/src/volume.rs`'s export docs, the 64-byte
 * facts record's fields the volume worker's facts reply parses, the stack
 * order the page already sorts by Instance Number, then file name, then
 * frame, and the D8 ruling that a named plane's still index runs over that
 * plane's own axis, starting at the axis centre, while the acquired plane
 * starts at the slice holding the cell's current image. Every number here
 * is synthetic.
 */

import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { describe, expect, it, vi } from "vitest";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const source = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", source, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration).map(node => [node.name?.text, node.getText(parsed)]));
const declarations = parsed.statements.filter(ts.isVariableStatement).flatMap(node => Array.from(node.declarationList.declarations));
const constants = new Map(declarations
  .filter(node => ts.isVariableDeclaration(node))
  .map(node => [node.name.getText(parsed), node.getText(parsed)]));

function page(names: string[], globals: Record<string, unknown> = {}) {
  if (names.some(name => [
    "showIndex", "syncRemoteMprScrubber", "volumeSetMode", "volumeThicknessCommit", "volumeTrap",
    "volumeFusionEnter", "volumeFusionSync", "syncVolumeBar",
  ].includes(name))) {
    names = [...new Set([...names, "volumeBetweenOwns"])];
  }
  if (names.some(name => ["volumeBetweenToggle", "syncVolumeBar"].includes(name))) {
    names = [...new Set([...names, "volumeFusionOwns", "volumeSegOwns", "mprSegState"])];
  }
  if (names.includes("volumeSeriesId")) names = [...names, "volumeNextSeriesId"];
  if (names.includes("changeMprSeg")) names = [...new Set([...names, "canChangeMprSeg", "volumeBetweenOwns"])];
  if (names.some(name => ["volumeConstructCell", "volumeSendPlane", "volumeSendWindow", "volumeSendProbe", "volumeLeaveCell"].includes(name))) {
    names = [...new Set([...names, "volumeViewportSeries"])];
  }
  if (names.some(name => ["loadSeries", "volumeSetMode", "volumeLeaveCell", "volumePrepareCell"].includes(name))) {
    names = [...new Set([...names, "volumeFusionSourceLeaving", "volumeFusionLeave"])];
  }
  if (names.includes("onPointerDown")) names = [...new Set([...names, "beginSegGesture", "startPromptGesture"])];
  if (names.includes("volumeFlush")) names = [...new Set([...names, "volumeFlushRayCost"])];
  const context = createContext({
    mixedScene: null, slideOwns: () => false,
    displayBinding: null,
    promptArm: null, promptGesture: null, promptFlight: null, promptExportFlight: null,
    promptPreview: { hidden: true }, promptNotice: { textContent: "" },
    noteInput: { hidden: true }, modal: { hidden: true }, drag: null, move: null, draft: null,
    syncFilter: vi.fn(), syncAxisControls: () => false, remoteOwners: new Map(), remoteOwnerAt: () => null, remoteReadingActive: () => false, remotePendingAt: () => false, Error, AbortController, Number, Map, Set, Array, Object, Promise, JSON, Math, Boolean, String, isNaN, parseInt, parseFloat, viewports: [], activeCell: -1, retireSegFile: vi.fn(), segEditGesture: null, segEditJob: null, syncSegEditor: vi.fn(), cancelSegGesture: vi.fn(), hideSegCursor: vi.fn(), acquiredSeg: null, acquiredSegJob: null, acquiredSegControls: null, remoteConfig: null, remoteConfigSettled: true, remoteStagedMeta: null, remoteStagedReading: null, rayCostProposal: null, volumeClearRayCost: vi.fn(), volumeSyncRayCost: vi.fn(), seriesOf: () => null, ...globals });
  for (const [name, text] of constants) {
    if (names.includes(name) && /^(VOLUME|FUSION)_/.test(name)) runInContext(text, context);
  }
  for (const name of names) {
    if (!/^(VOLUME|FUSION)_/.test(name)) {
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

describe("F123 proposed chunk cost", () => {
  it("defers the proposed camera until the addressed frame flush", () => {
    const held = { zoom: 1 };
    const proposed = { zoom: 2 };
    const vp = { cell: 0, mprRayControls: held, mprResizeDirty: false };
    const setControls = vi.fn((_vp: typeof vp, controls: typeof held) => { vp.mprRayControls = controls; });
    const schedule = vi.fn();
    const clear = vi.fn();
    const send = vi.fn();
    const p = page(["volumeApplyRayCost", "volumeFlushRayCost"], {
      activeCell: 0,
      activeViewport: () => vp, volumeRayCostCurrent: () => true,
      volumeRayCostSettled: () => !vp.mprResizeDirty, volumeSyncDepthControl: vi.fn(), volumeLayout: vi.fn(),
      volumeClearRayCost: clear, volumeSendRay: send,
      volumeSetRayControls: setControls, volumeSchedule: schedule,
      rayCostProposal: { vp, controls: proposed, facts: {} },
    });
    p.call("volumeApplyRayCost");
    expect(vp.mprRayControls).toBe(held);
    expect(setControls).not.toHaveBeenCalled();
    expect(schedule).toHaveBeenCalledOnce();
    vp.mprResizeDirty = true;
    p.call("volumeFlushRayCost", vp);
    expect(clear).toHaveBeenCalledWith(vp);
    expect(vp.mprRayControls).toBe(held);
    expect(send).not.toHaveBeenCalled();
  });
});

describe("F251 MPR segmentation publication", () => {
  it("offers Surface Segmentation as an overlay and isolates its outline style", () => {
    const surface = { file: { name: "mesh.dcm" }, info: { overlayKind: "surface", seriesUid: "1.2.3" } };
    const binary = { file: { name: "mask.dcm" }, info: { overlayKind: "seg-binary" } };
    const acquired = {
      file: { name: "slice.dcm" }, info: { seriesUid: "1.2.4", frames: 1, modality: "CT" },
    };
    const series = new Map<string, unknown>();
    let offered: unknown;
    const picker = {
      rows: [binary, surface], binaryStyle: "both",
      file: { value: "1", disabled: false }, style: { value: "both", disabled: false },
      apply: { disabled: false }, clear: { disabled: false },
    };
    const p = page(["groupSeries", "numeric", "syncAcquiredSegPicker", "mprCell"], {
      FRAME_LIST_CAP: 100, seriesList: [], seriesByKey: series, drawable: () => true,
      videoImage: () => false, showAcquiredSegPicker: (rows: unknown) => { offered = rows; },
      activeViewport: () => null, acquiredSegControls: picker,
    });
    p.call("groupSeries", [acquired, surface, binary]);
    expect([...series.keys()]).toEqual(["uid:1.2.4"]);
    expect(offered).toEqual([surface, binary]);
    p.call("syncAcquiredSegPicker");
    expect(picker.style).toEqual({ value: "outline", disabled: true });
    picker.file.value = "0";
    p.call("syncAcquiredSegPicker");
    expect(picker.style).toEqual({ value: "both", disabled: false });
  });

  it("changes the accepted revision only for the current cell, generation and residency", async () => {
    const vp = {
      cell: 2, mprMode: "oblique", mprGeneration: 3, mprResidency: 7,
      mprFacts: { width: 4 }, mprShownSnap: { mode: "oblique" },
      mprSeg: { selected: true, generation: 3, residencyId: 7, revision: 4 },
    };
    const buffer = new ArrayBuffer(5);
    const controls = {
      rows: [{ file: { size: 5, arrayBuffer: async () => buffer } }],
      file: { value: "0" }, style: { value: "both" }, notice: { textContent: "" },
    };
    let response: ((value: unknown) => void) | undefined;
    let sent: unknown;
    let transferred: unknown;
    const betweenOwnership: unknown[] = [];
    const p = page(["changeMprSeg", "mprSegState", "mprCell", "volumeSegOwns"], {
      syncVolumeBar: (target: unknown) => {
        expect(target).toBe(vp);
        betweenOwnership.push(p.call("volumeSegOwns", target));
      },
      acquiredSegControls: controls, volumeNextId: 1, remoteOwns: () => false,
      volumeViewportSeries: () => 5, syncAcquiredSegPicker: () => undefined, volumeSchedule: () => undefined,
      volumeSend: (message: unknown, transfer: unknown, reply: (value: unknown) => void) => {
        sent = message;
        transferred = transfer;
        response = reply;
        return true;
      },
    });
    const request = p.call("changeMprSeg", vp, controls, false);
    await vi.waitFor(() => expect(response).toBeTypeOf("function"));
    expect(sent).toMatchObject({
      kind: "seg-selection", viewport: 2, generation: 3, residencyId: 7,
      series: 5, expectedRevision: 4, style: 3, buffer,
    });
    expect(transferred).toEqual([buffer]);
    response?.({ ok: false, name: "seg-source" });
    await request;
    expect(vp.mprSeg.revision).toBe(4);
    expect(controls.notice.textContent).toContain("seg-source");
    expect(betweenOwnership).toEqual([true, true]);

    const cleared = p.call("changeMprSeg", vp, controls, true);
    expect(sent).toMatchObject({ style: 0, expectedRevision: 4 });
    expect(transferred).toBeNull();
    response?.({ ok: true, viewport: 2, generation: 3, residencyId: 7, series: 5, segRevision: 5 });
    await cleared;
    expect(vp.mprSeg).toMatchObject({ revision: 5, selected: false });
    expect(betweenOwnership.slice(-2)).toEqual([true, false]);

    response = undefined;
    const afterReplace = p.call("changeMprSeg", vp, controls, false);
    await vi.waitFor(() => expect(response).toBeTypeOf("function"));
    vp.mprGeneration += 1;
    (response as typeof response | ((value: unknown) => void))?.({
      ok: true, viewport: 2, generation: 3, residencyId: 7, series: 5, segRevision: 6,
    });
    await afterReplace;
    expect(p.call("mprSegState", vp)).toBeNull();
    expect(vp.mprSeg.revision).toBe(5);
    expect(betweenOwnership.slice(-2)).toEqual([true, false]);

    response = undefined;
    const applied = p.call("changeMprSeg", vp, controls, false);
    await vi.waitFor(() => expect(response).toBeTypeOf("function"));
    expect(sent).toMatchObject({ generation: 4, expectedRevision: 0, style: 3 });
    (response as typeof response | ((value: unknown) => void))?.({
      ok: true, viewport: 2, generation: 4, residencyId: 7, series: 5, segRevision: 1,
    });
    await applied;
    expect(vp.mprSeg).toMatchObject({ selected: true, generation: 4, residencyId: 7, revision: 1 });
    expect(betweenOwnership).toEqual([true, true, true, false, true, false, true, true]);
  });

  it("applies camera and resize receipts only to the current opaque surface", () => {
    const control = { azimuthDeg: 180, elevationDeg: 0, panXmm: 2, panYmm: 0, zoom: 1.5 };
    const state = { generation: 3, residencyId: 7, revision: 4, solid: true, box: [200, 200] };
    const vp = {
      cell: 2, mprMode: "solid", mprGeneration: 3, mprResidency: 7, mprSeg: state,
      mprShownSnap: { mode: "solid", controls: null, ray: {} },
    };
    const messages: unknown[] = [];
    const callbacks: Array<(reply: unknown) => void> = [];
    const layout = vi.fn();
    const p = page(["volumeSendSolid", "mprSegState"], {
      volumeNextId: 10, volumeViewportSeries: () => 5, volumeLayout: layout,
      volumeSend: (message: unknown, _transfer: unknown, callback: (reply: unknown) => void) => {
        messages.push(message);
        callbacks.push(callback);
        return true;
      },
    });
    const accepted = {
      ok: true, viewport: 2, generation: 3, series: 5,
      residencyId: 7, segRevision: 4, millimetresPerPixel: 0.2,
    };
    p.call("volumeSendSolid", vp, "solid-camera", control);
    p.call("volumeSendSolid", vp, "solid-camera", { ...control, zoom: 2 });
    callbacks.shift()?.({ ...accepted, id: 10 });
    expect(vp.mprShownSnap.controls).toBeNull();
    callbacks.shift()?.({ ...accepted, id: 11 });
    expect(vp.mprShownSnap.controls).toMatchObject({ zoom: 2 });
    expect(messages[1]).toMatchObject({
      kind: "solid-camera", viewport: 2, generation: 3, series: 5,
      residencyId: 7, expectedRevision: 4, zoom: 2,
    });
    p.call("volumeSendSolid", vp, "solid-resize", { width: 330, height: 250, dpr: 2 });
    callbacks.shift()?.({ ...accepted, id: 12 });
    expect(layout).toHaveBeenCalledOnce();
    expect(state.box).toEqual([330, 250]);
    p.call("volumeSendSolid", vp, "solid-resize", { width: 600, height: 250, dpr: 2 });
    vp.mprGeneration += 1;
    callbacks.shift()?.({ ...accepted, id: 13 });
    expect(layout).toHaveBeenCalledOnce();
    expect(state.box).toEqual([330, 250]);
  });

  it("preserves a replacement surface when an older recovery fallback arrives", () => {
    const plane = { mode: "acquired", index: 0, rotation: 0 };
    const solid = { mode: "solid", rotation: 0 };
    const selection = { generation: 3, residencyId: 7, revision: 5, selected: true, solid: true, plane };
    const vp = {
      cell: 2, mprMode: "solid", mprGeneration: 3, mprResidency: 7,
      mprSeg: selection, mprShownSnap: solid,
    };
    const restore = vi.fn();
    const status = { textContent: "" };
    const p = page(["volumeSolidFallback", "mprSegState", "mprCell"], {
      viewports: [null, null, vp], volumeViewportSeries: () => 5, volumeRefusalRestore: restore, status,
    });
    const fallback = { viewport: 2, generation: 3, series: 5, residencyId: 7, segRevision: 5 };
    p.call("volumeSolidFallback", { ...fallback, generation: 2 });
    p.call("volumeSolidFallback", { ...fallback, segRevision: 4 });
    expect(vp.mprShownSnap).toBe(solid);
    expect(selection.selected).toBe(true);
    expect(restore).not.toHaveBeenCalled();
    p.call("volumeSolidFallback", fallback);
    expect(vp.mprShownSnap).toBe(plane);
    expect(selection.selected).toBe(false);
    expect(restore).toHaveBeenCalledWith(vp);
    expect(status.textContent).toContain("orthographic plane is shown");
  });
});

describe("F255 3D volume presentation", () => {
  it.each(["resolve", "reject"])("a retired file read cannot %s into the replacement stage", async (settle) => {
    let settleOld!: (bytes: ArrayBuffer) => void;
    let clearOld!: (error: Error) => void;
    let settleNew!: (bytes: ArrayBuffer) => void;
    const oldFile = { arrayBuffer: () => new Promise<ArrayBuffer>((resolve, reject) => {
      settleOld = resolve;
      clearOld = reject;
    }) };
    const newFile = { arrayBuffer: () => new Promise<ArrayBuffer>((resolve) => { settleNew = resolve; }) };
    const stages = new Map();
    const waiters = new Map();
    const constructed: number[] = [];
    const notices: string[] = [];
    const p = page(["volumeStageSeries", "volumeDispose", "mprCell"], {
      volumeRaf: 0, volumeWorker: null, volumeClearRemoteCohorts: () => undefined, volumePending: new Map(),
      volumeStagedKeys: stages, volumeStageWaiters: waiters, volumeSeriesIds: new Map(),
      seriesOf: (vp: { file: unknown }) => ({ images: [{ file: vp.file }] }),
      volumeStagePlan: () => [{ instance: 0, stack: 0 }], volumeSeriesId: () => 5, volumeNextId: 1,
      volumeSend: (_message: unknown, _transfer: unknown, reply: (value: unknown) => void) => reply({ ok: true }),
      volumeConstructCell: (vp: { cell: number }) => constructed.push(vp.cell),
      volumeSentence: (message: string) => notices.push(message),
    });
    const cell = (cell: number, file: unknown, generation: number) => ({ cell, mprGeneration: generation, mprMode: "ray", seriesKey: "same", file });
    const retired = cell(0, oldFile, 1);
    p.call("volumeStageSeries", retired, 1);
    p.call("volumeDispose");
    retired.mprGeneration += 1;
    p.call("volumeStageSeries", cell(1, newFile, 3), 3);
    p.call("volumeStageSeries", cell(2, newFile, 4), 4);
    if (settle === "resolve") settleOld(new ArrayBuffer(1));
    else clearOld(new Error("retired read"));
    await Promise.resolve();
    expect(waiters.get("same")).toHaveLength(1);
    expect(notices).toEqual([]);
    settleNew(new ArrayBuffer(1));
    await Promise.resolve();
    expect(constructed).toEqual([1, 2]);
  });

  it.each(["before bytes", "before acknowledgment"])("a joined ray finishes when the first cell leaves %s", async (when) => {
    let resolveRead!: (bytes: ArrayBuffer) => void;
    let acknowledge!: (reply: { ok: boolean }) => void;
    const file = { arrayBuffer: () => new Promise<ArrayBuffer>((resolve) => { resolveRead = resolve; }) };
    const sent: { viewport: number; generation: number }[] = [];
    const constructed: number[] = [];
    const p = page(["volumeStageSeries", "mprCell"], {
      volumeStagedKeys: new Map(), volumeStageWaiters: new Map(),
      seriesOf: () => ({ images: [{ file }] }), volumeStagePlan: () => [{ instance: 0, stack: 0 }],
      volumeSeriesId: () => 5, volumeNextId: 1,
      volumeSend: (message: { viewport: number; generation: number }, _bytes: unknown, reply: typeof acknowledge) => {
        sent.push(message);
        acknowledge = reply;
      },
      volumeConstructCell: (vp: { cell: number }) => constructed.push(vp.cell),
    });
    const owner = { cell: 0, mprMode: "ray", seriesKey: "same", mprGeneration: 4 };
    const joined = { ...owner, cell: 1, mprGeneration: 7 };
    const leave = () => { owner.mprMode = "stack"; owner.mprGeneration += 1; };
    p.call("volumeStageSeries", owner, 4);
    p.call("volumeStageSeries", joined, 7);
    if (when === "before bytes") leave();
    resolveRead(new ArrayBuffer(1));
    await Promise.resolve();
    expect(sent).toMatchObject([when === "before bytes" ? { viewport: 1, generation: 7 } : { viewport: 0, generation: 4 }]);
    if (when === "before acknowledgment") leave();
    acknowledge({ ok: true });
    expect(constructed).toEqual([1]);
  });

  it("ignores both messages and errors delivered by a retired worker", () => {
    const workers: Array<{ onerror?: () => void; onmessage?: (event: unknown) => void; terminate: () => void }> = [];
    const accepted: unknown[] = [];
    let traps = 0;
    const p = page(["volumeEnsure", "volumeDispose"], {
      volumeWorker: null, volumeSpawn: 0, volumeRaf: 0,
      volumeSeriesIds: new Map(), volumeStagedKeys: new Map(), volumeStageWaiters: new Map(), volumePending: new Map(),
      volumeClearRemoteCohorts: () => undefined,
      volumeTrap: () => { traps += 1; }, volumeReply: (message: unknown) => accepted.push(message),
      Worker: class {
        constructor() { workers.push(this); }
        terminate() { /* the queued test events can still be delivered */ }
      },
    });
    p.call("volumeEnsure");
    const old = workers.at(0);
    p.call("volumeDispose");
    old?.onmessage?.({ data: "disposed" });
    p.call("volumeEnsure");
    old?.onerror?.();
    old?.onmessage?.({ data: "replaced" });
    workers.at(1)?.onmessage?.({ data: "current" });
    expect(accepted).toEqual(["current"]);
    expect(traps).toBe(0);
  });

  it("queues release behind an unacknowledged local construct", () => {
    const messages: Record<string, unknown>[] = [];
    let constructed: ((value: unknown) => void) | undefined;
    const vp = { cell: 0, seriesKey: "old", mprMode: "ray", mprGeneration: 7, mprResidency: 0, dom: {} };
    const noop = () => undefined;
    const p = page(["volumeConstructCell", "volumeLeaveCell", "mprCell"], {
      drag: null, volumeSeriesId: () => 5, volumeNextId: 1, activeCell: 0,
      clearCursor: noop, syncStage: noop, paintEdges: noop, paintOverlays: noop,
      scheduleLink: noop, scheduleHistogram: noop, volumeSchedule: noop, currentImage: () => null,
      volumeSend: (message: Record<string, unknown>, _transfer: unknown, reply: (value: unknown) => void) => {
        messages.push(message);
        if (message.kind === "construct") constructed = reply;
      },
    });
    p.call("volumeConstructCell", vp, 7);
    p.call("volumeLeaveCell", vp);
    constructed?.({ ok: true, residencyId: 9 });
    expect(messages).toMatchObject([{ kind: "construct", series: 5, generation: 7 }, { kind: "release", series: 5, generation: 7 }]);
    expect(vp.mprResidency).toBe(0);
  });

  it("clears only the matching ray drag when capture is lost", () => {
    const held = { id: 3, volumeRay: true };
    const p = page(["volumeLostPointerCapture"], { drag: held });
    p.call("volumeLostPointerCapture", { pointerId: 4 });
    expect(p.context.drag).toBe(held);
    p.call("volumeLostPointerCapture", { pointerId: 3 });
    expect(p.context.drag).toBeNull();
  });

  it("takes the surface only for the latest matching generation, camera and volume", () => {
    const vp = {
      mprMode: "ray", mprGeneration: 3, mprSendSeq: 5, mprResidency: 7,
      mprRemote: { shown: false }, mprShownSnap: null, mprPlaneDirty: false,
      remoteDisplayed: true, dom: { remoteWrap: { hidden: false } },
    };
    let shown = 0;
    let scheduled = 0;
    const p = page(["volumeRayReply"], {
      syncStage: () => { shown += 1; }, volumeSchedule: () => { scheduled += 1; },
      remoteSyncViewportChrome: () => undefined, volumeLayout: () => undefined,
      paintEdges: () => undefined, paintOverlays: () => undefined,
    });
    const reply = { ok: true, kind: "rayFacts", residencyId: 7, residentBricks: 1, totalBricks: 2 };
    p.call("volumeRayReply", vp, 2, 5, reply);
    p.call("volumeRayReply", vp, 3, 4, reply);
    expect(vp.mprRemote.shown).toBe(false);
    expect(vp.dom.remoteWrap.hidden).toBe(false);
    expect(shown).toBe(0);
    p.call("volumeRayReply", vp, 3, 5, reply);
    expect(vp.mprRemote.shown).toBe(true);
    expect(vp.dom.remoteWrap.hidden).toBe(true);
    expect(vp.mprShownSnap).toMatchObject({ mode: "ray", ray: reply });
    expect(vp.mprPlaneDirty).toBe(true);
    expect(scheduled).toBe(1);
  });

  it("keeps an acquired image outside the 3D surface when the initial ray refuses", () => {
    // At the zoom 8 capacity ceiling, F-120, so the refusal is final.
    const vp = {
      mprMode: "ray", mprGeneration: 3, mprSendSeq: 5, mprResidency: 7, mprShownSnap: null,
      mprRayControls: { azimuthDeg: 0, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 8 },
    };
    const replies: unknown[] = [];
    let returned = 0;
    const p = page(["VOLUME_RAY_CAPACITY_ZOOM", "volumeRayReply", "volumeRayFit"], {
      volumeLeaveCell: () => { returned += 1; },
      volumeRefuseSentence: (reply: unknown) => replies.push(reply),
    });
    const refused = { ok: false, name: "ray-capacity", residencyId: 7 };
    p.call("volumeRayReply", vp, 3, 4, refused);
    expect(returned).toBe(0);
    p.call("volumeRayReply", vp, 3, 5, refused);
    expect(returned).toBe(1);
    expect(replies).toEqual([refused]);
  });

  it("restores the drawn Depth when a newer input was queued before that draw was accepted", () => {
    const camera = { azimuthDeg: 0, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 1 };
    const vp = {
      cell: 0, mprMode: "ray", mprGeneration: 3, mprSendSeq: 0, mprResidency: 7,
      mprRayControls: { ...camera, depth: 0.25 }, mprShownSnap: null, mprPlaneDirty: false,
    };
    const replies: Array<(reply: unknown) => void> = [];
    const p = page(["volumeSendRay", "volumeRayReply", "volumeRefusalRestore", "volumeRayControls"], {
      volumeNextId: 1, volumeViewportSeries: () => 1,
      volumeSend: (_message: unknown, _transfer: unknown, reply: (value: unknown) => void) => replies.push(reply),
      volumeLayout: vi.fn(), syncStage: vi.fn(), paintEdges: vi.fn(), paintOverlays: vi.fn(),
      volumeRefuseSentence: vi.fn(),
    });

    p.call("volumeSendRay", vp);
    vp.mprRayControls = { ...camera, depth: 0.75 };
    vp.mprPlaneDirty = true;
    replies[0]!({ ...camera, ok: true, kind: "rayFacts", residencyId: 7, residentBricks: 1, totalBricks: 1 });

    vp.mprPlaneDirty = false;
    p.call("volumeSendRay", vp);
    replies[1]!({ ok: false, name: "ray-capacity", residencyId: 7 });
    expect(vp.mprRayControls).toEqual({ ...camera, depth: 0.25 });
  });
});

describe("F120 ray level readout", () => {
  function readout() {
    return page(["VOLUME_RAY_LOD_UNAVAILABLE", "volumeRayLodText"]);
  }

  it("names the selected level and the bricks the ray binds at it", () => {
    const facts = {
      residentBricks: 4, totalBricks: 9,
      lod: { state: "available", level: 2, visibleBricks: 3, totalBricks: 4 },
    };
    expect(readout().call("volumeRayLodText", facts)).toBe(
      "Level 2 selected, 3 of 4 bricks in view. Drawing level 2, 4 of 9 bricks bound.",
    );
  });

  it("names each reason a level is unavailable and shows nothing without facts", () => {
    const p = readout();
    const text = (state: string) => p.call("volumeRayLodText", { lod: { state, level: 0, visibleBricks: 0, totalBricks: 0 } });
    expect(text("pyramid-descriptors")).toBe("Level selection unavailable: a slice's padding could not be read");
    expect(text("pyramid-refused")).toBe("Level selection unavailable: the coarse levels were refused");
    expect(text("pyramid-budget")).toBe("Level selection unavailable: the coarse levels do not fit the memory budget");
    expect(text("no-view")).toBe("Level selection unavailable: there is no view");
    // A tier C cell never receives ray facts, so it shows no readout.
    expect(p.call("volumeRayLodText", undefined)).toBe("");
    expect(p.call("volumeRayLodText", { residentBricks: 1, totalBricks: 1 })).toBe("");
  });

  it("shows a compact chip so the 3D bar stays one line", () => {
    const p = page(["volumeRayLodChip"]);
    expect(p.call("volumeRayLodChip", {
      lod: { state: "available", level: 2, visibleBricks: 3, totalBricks: 4 },
    })).toBe("Level 2, 3/4 bricks");
    expect(p.call("volumeRayLodChip", { lod: { state: "pyramid-refused" } })).toBe("Level unavailable");
    expect(p.call("volumeRayLodChip", undefined)).toBe("");
  });

  it("says which level a ray-capacity refusal selected and what stays shown", () => {
    const sentences: string[] = [];
    const p = page(["VOLUME_RAY_CAPACITY_ZOOM", "volumeRefuseSentence"], { volumeSentence: (text: string) => sentences.push(text) });
    const lod = { state: "available", level: 3, visibleBricks: 2, totalBricks: 2 };
    p.call("volumeRefuseSentence", { ok: false, name: "ray-capacity", lod }, true);
    p.call("volumeRefuseSentence", { ok: false, name: "ray-capacity", lod }, false);
    p.call("volumeRefuseSentence", { ok: false, name: "ray-capacity", lod: { state: "pyramid-budget" } });
    p.call("volumeRefuseSentence", { ok: false, name: "ray-camera" });
    expect(sentences).toEqual([
      "The volume route refused: ray-capacity. More level 3 bricks are in view than the GPU can bind, so the previous 3D view stays. " +
        "Level 3 is selected for this view and cannot be drawn.",
      "The volume route refused: ray-capacity. Even at zoom 8, more level 3 bricks are in view than the GPU can bind. " +
        "Level 3 is selected for this view and cannot be drawn.",
      "The volume route refused: ray-capacity.",
      "The volume route refused: ray-camera.",
    ]);
  });

  it("opens a too-large first 3D entry at the widest zoom the device can draw", () => {
    const vp: Record<string, unknown> = {
      mprMode: "ray", mprGeneration: 3, mprSendSeq: 5, mprResidency: 7, mprShownSnap: null,
      mprRayControls: { azimuthDeg: 0, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 1 }, mprCapacityZoom: 0,
    };
    const sent: number[] = [];
    const sentences: string[] = [];
    let left = 0;
    const p = page(["VOLUME_RAY_CAPACITY_ZOOM", "volumeRayReply", "volumeRayFit"], {
      // The frame flush sends the dirty camera and advances the sequence.
      volumeSchedule: () => {
        expect(vp.mprPlaneDirty).toBe(true);
        vp.mprPlaneDirty = false;
        vp.mprSendSeq = Number(vp.mprSendSeq) + 1;
        sent.push((vp.mprRayControls as { zoom: number }).zoom);
      },
      volumeLeaveCell: () => { left += 1; },
      volumeRefuseSentence: () => sentences.push("refused"),
      volumeSentence: (text: string) => sentences.push(text),
      volumeLayout: () => {}, syncStage: () => {}, paintEdges: () => {}, paintOverlays: () => {},
    });
    const refused = { ok: false, name: "ray-capacity", residencyId: 7, lod: { state: "available", level: 2 } };
    p.call("volumeRayReply", vp, 3, 5, refused);
    p.call("volumeRayReply", vp, 3, 6, refused);
    expect(sent).toEqual([2, 4]);
    expect(left).toBe(0);
    p.call("volumeRayReply", vp, 3, 7, {
      ok: true, kind: "rayFacts", residencyId: 7, generation: 3, zoom: 4, residentBricks: 4, totalBricks: 4,
    });
    expect(sentences).toEqual([
      "3D opened at zoom 4, because the whole volume needs more GPU bricks than this device can bind. Zoom out to see more, up to that limit.",
    ]);
    expect(vp.mprCapacityZoom).toBe(0);
  });

  it("does not report a stale capacity zoom on a later entry", () => {
    // Review pass 2, D1: a retry left in flight when the cell left 3D must
    // not label the next entry, which starts again at the fit.
    const vp: Record<string, unknown> = {
      mprMode: "ray", mprGeneration: 3, mprSendSeq: 5, mprResidency: 7, mprShownSnap: null,
      mprRayControls: { azimuthDeg: 0, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 1 }, mprCapacityZoom: 2,
    };
    const sentences: string[] = [];
    const p = page(["VOLUME_RAY_CAPACITY_ZOOM", "volumeRayReply", "volumeRayFit"], {
      volumeSentence: (text: string) => sentences.push(text),
      volumeLayout: () => {}, syncStage: () => {}, paintEdges: () => {}, paintOverlays: () => {},
    });
    p.call("volumeRayReply", vp, 3, 5, {
      ok: true, kind: "rayFacts", residencyId: 7, generation: 3, zoom: 1, residentBricks: 1, totalBricks: 1,
    });
    expect(sentences).toEqual([]);
    expect(vp.mprCapacityZoom).toBe(0);
  });

  it("stops retrying at zoom 8 and leaves the cell", () => {
    const vp: Record<string, unknown> = {
      mprMode: "ray", mprGeneration: 3, mprSendSeq: 5, mprResidency: 7, mprShownSnap: null,
      mprRayControls: { azimuthDeg: 0, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 8 }, mprCapacityZoom: 8,
    };
    let sent = 0;
    let left = 0;
    const p = page(["VOLUME_RAY_CAPACITY_ZOOM", "volumeRayReply", "volumeRayFit"], {
      volumeSchedule: () => { sent += 1; },
      volumeLeaveCell: () => { left += 1; },
      volumeRefuseSentence: () => {},
    });
    p.call("volumeRayReply", vp, 3, 5, { ok: false, name: "ray-capacity", residencyId: 7 });
    expect(sent).toBe(0);
    expect(left).toBe(1);
  });

  it("keeps an established 3D view when a later camera exceeds capacity", () => {
    const vp: Record<string, unknown> = {
      mprMode: "ray", mprGeneration: 3, mprSendSeq: 5, mprResidency: 7, mprShownSnap: { mode: "ray" },
      mprRayControls: { azimuthDeg: 0, elevationDeg: 0, panXmm: 0, panYmm: 0, zoom: 1 }, mprPlaneDirty: false,
    };
    let sent = 0;
    let restored = 0;
    const held: boolean[] = [];
    const p = page(["VOLUME_RAY_CAPACITY_ZOOM", "volumeRayReply", "volumeRayFit"], {
      volumeSchedule: () => { sent += 1; },
      volumeRefusalRestore: () => { restored += 1; },
      volumeRefuseSentence: (_reply: unknown, kept: boolean) => held.push(kept),
    });
    p.call("volumeRayReply", vp, 3, 5, { ok: false, name: "ray-capacity", residencyId: 7 });
    expect(sent).toBe(0);
    expect(restored).toBe(1);
    expect(held).toEqual([true]);
  });
});

describe("F256 3D appearance presentation", () => {
  function appearancePage() {
    const messages: Array<{ message: Record<string, unknown>; settle: (reply: unknown) => void }> = [];
    const notices: unknown[] = [];
    const rendered: unknown[] = [];
    const schedules = { count: 0 };
    const worker = {};
    const vp = {
      cell: 2, mprGeneration: 4, mprResidency: 9, mprSeriesKey: "original",
      seriesKey: "original", mprTransferred: true, mprSendSeq: 5,
      mprMode: "ray", mprRayFacts: { residencyId: 9, generation: 4 }, mprShownSnap: { mode: "ray" },
      mprRayAppearanceFlight: null, mprRayAppearance: null as unknown,
      dom: { cell: { getBoundingClientRect: () => ({ width: 800, height: 600 }) }, mprRayAppearance: {} },
    };
    const p = page(["volumeRayAppearanceShown", "volumeSendRayAppearance", "volumeRayAppearanceAction",
      "showIndex", "volumePrepareCell", "volumeRayReply", "volumeSetMode", "mprCell"], {
      volumeWorker: worker, volumeNextId: 100, volumeViewportSeries: () => 7,
      volumeSend: (message: Record<string, unknown>, _transfer: unknown, settle: (reply: unknown) => void) => {
        messages.push({ message, settle });
        return true;
      },
      volumeRayAppearanceBusy: () => undefined,
      volumeRenderRayAppearance: () => rendered.push(vp.mprRayAppearance),
      volumeRefuseSentence: (reply: unknown) => notices.push(reply),
      volumeEntryRefusal: () => null, volumeEnsure: () => true,
      hideFault: () => undefined, volumeSeriesId: () => 7, volumeCellCanvas: () => ({}),
      syncVolumeBar: () => undefined, window: { devicePixelRatio: 1 },
      seriesOf: (cell: typeof vp) => ({ key: cell.seriesKey, images: [{}] }),
      volumeAxisExtent: () => 0, volumeSchedule: () => { schedules.count += 1; },
      volumeLayout: () => undefined, syncStage: () => undefined,
      paintEdges: () => undefined, paintOverlays: () => undefined, remoteOwns: () => false,
      volumeRayFit: () => ({}), drag: null, clearCursor: () => undefined,
      scheduleLink: () => undefined, scheduleHistogram: () => undefined,
    });
    const reply = (id: number, facts: Record<string, unknown> = {}) => ({
      kind: "rayAppearanceFacts", id, ok: true, viewport: 2, generation: 4, residencyId: 9,
      opacity: "flat", colour: "grayscale", ambient: 1, diffuse: 0, planes: [], centre: [10, 20, 30],
      ...facts,
    });
    return { p, vp, messages, notices, rendered, reply, schedules };
  }

  it("redraws the held camera when diffuse crosses 0", () => {
    // F-296. Diffuse crossing 0 rebinds bricks in the worker, and only a
    // ray reply carries the new brick counts and level readout.
    const { p, vp, messages, reply, schedules } = appearancePage();
    const send = (diffuse: number, id: number) => {
      p.call("volumeSendRayAppearance", vp, { kind: "shade", ambient: 1 - diffuse, diffuse });
      messages.at(-1)?.settle(reply(id, { ambient: 1 - diffuse, diffuse }));
    };
    (vp as Record<string, unknown>).mprPlaneDirty = false;
    send(0.25, 100);
    expect(schedules.count).toBe(1);
    expect((vp as Record<string, unknown>).mprPlaneDirty).toBe(true);
    (vp as Record<string, unknown>).mprPlaneDirty = false;
    send(0.5, 101);
    expect(schedules.count).toBe(1);
    send(0, 102);
    expect(schedules.count).toBe(2);
  });

  it("commits only the exact appearance reply and leaves the held ray on refusal or source change", () => {
    const { p, vp, messages, notices, rendered, reply } = appearancePage();
    const presentation = vp.mprShownSnap;
    const colour = { kind: "colour", preset: "stops" };
    expect(p.call("volumeSendRayAppearance", vp, colour)).toBe(true);
    expect(p.call("volumeSendRayAppearance", vp, { kind: "reset" })).toBe(false);
    expect(messages[0]?.message).toEqual({ kind: "rayAppearance", id: 100, generation: 4,
      viewport: 2, series: 7, residencyId: 9, change: colour });
    expect(vp.mprRayAppearance).toBeNull();
    expect(rendered.at(-1)).toBeNull();
    messages[0]?.settle(reply(101, { colour: "stops" }));
    expect(vp.mprRayAppearance).toBeNull();
    expect(notices).toEqual([{ name: "ray-not-presented" }]);
    expect(p.call("volumeSendRayAppearance", vp, colour)).toBe(true);
    const applied = reply(101, { colour: "stops" });
    messages[1]?.settle(applied);
    expect(vp.mprRayAppearance).toBe(applied);
    expect(p.call("volumeSendRayAppearance", vp, { kind: "shade", ambient: 0.5, diffuse: 0 })).toBe(true);
    messages[2]?.settle({ ok: false, name: "ray-appearance" });
    expect(rendered.at(-1)).toBe(applied);
    expect(vp.mprShownSnap).toBe(presentation);
    expect(p.call("volumeSendRayAppearance", vp, { kind: "reset" })).toBe(true);
    vp.mprSeriesKey = "replacement";
    vp.mprGeneration += 1;
    vp.mprRayAppearance = null;
    messages[3]?.settle(reply(103));
    expect(vp.mprRayAppearance).toBeNull();
    expect(vp.mprRayAppearanceFlight).toBeNull();
    expect(notices).toEqual([{ name: "ray-not-presented" }, { ok: false, name: "ray-appearance" }]);
  });

  it("retires the appearance on a same-folder series change before the first different ray", async () => {
    const { p, vp, messages, notices, rendered, reply } = appearancePage();
    const clip = { originMm: [10, 20, 30], normal: [0, 0, 1] };
    expect(p.call("volumeSendRayAppearance", vp, { kind: "clip", planes: [clip] })).toBe(true);
    messages[0]?.settle(reply(100, { planes: [clip] }));
    expect(vp.mprRayAppearance).toMatchObject({ planes: [clip] });
    p.call("volumeSetMode", vp, "axial");
    p.call("volumeSetMode", vp, "ray");
    expect(vp.mprGeneration).toBe(4);
    expect(vp.mprRayAppearance).toMatchObject({ planes: [clip] });
    expect(await p.call("showIndex", vp, 1)).toBeUndefined();
    expect(messages).toHaveLength(1);
    expect(p.call("volumeSendRayAppearance", vp, { kind: "shade", ambient: 0.5, diffuse: 0 })).toBe(true);
    const sentEdit = messages[1];
    const oldSnap = vp.mprShownSnap;

    // loadSeries assigns the local key and asks showIndex to replace its
    // ray source. The canvas is already transferred to the same worker.
    vp.seriesKey = "different local series";
    expect(await p.call("showIndex", vp, 0, true)).toBe(true);
    expect(messages[2]?.message).toMatchObject({ kind: "release", generation: 4 });
    expect(messages[3]?.message).toMatchObject({ kind: "stage", generation: 5 });
    expect(vp.mprShownSnap).toBe(oldSnap);
    expect(vp.mprRayAppearance).toBeNull();
    expect(vp.mprRayAppearanceFlight).toBeNull();
    expect(p.call("volumeRayAppearanceShown", vp)).toBe(false);

    // The first accepted new ray still follows a visible ray snapshot.
    // Even a reused numeric residency cannot re-enable the old controls.
    vp.mprResidency = 9;
    vp.mprSeriesKey = vp.seriesKey;
    expect(p.call("volumeRayAppearanceShown", vp)).toBe(false);
    p.call("volumeRayReply", vp, 5, vp.mprSendSeq, {
      ok: true, kind: "rayFacts", generation: 5, residencyId: 9, residentBricks: 1, totalBricks: 1,
    });
    expect(p.call("volumeRayAppearanceShown", vp)).toBe(true);
    expect(rendered.at(-1)).toBeNull();
    expect(p.call("volumeSendRayAppearance", vp, { kind: "reset" })).toBe(true);
    const newFlight = vp.mprRayAppearanceFlight;
    sentEdit?.settle(reply(101, { ambient: 0.5, planes: [clip] }));
    expect(vp.mprRayAppearance).toBeNull();
    expect(vp.mprRayAppearanceFlight).toBe(newFlight);
    expect(notices).toEqual([]);
  });

  it("adds a clip only after the matched patient centre and flips only that clip", () => {
    const { p, vp, messages, reply } = appearancePage();
    const action = (kind: string) => ({ closest: () => ({ dataset: { rayControl: kind },
      closest: () => ({ dataset: { rayClipIndex: "0" } }) }) });
    p.call("volumeRayAppearanceAction", vp, action("add"));
    expect(messages[0]?.message.change).toEqual({ kind: "reset" });
    expect(messages).toHaveLength(1);
    messages[0]?.settle(reply(100));
    const clip = { originMm: [10, 20, 30], normal: [0, 0, 1] };
    expect(messages[1]?.message.change).toEqual({ kind: "clip", planes: [clip] });
    messages[1]?.settle(reply(101, { planes: [clip] }));
    p.call("volumeRayAppearanceAction", vp, action("flip"));
    expect(messages[2]?.message.change).toEqual({ kind: "clip", planes: [{ ...clip, normal: [0, 0, -1] }] });
    expect(vp.mprRayAppearance).toMatchObject({ planes: [clip] });
  });
});

describe("F203 remote MPR admission", () => {
  const identity = { studyUid: "2.25.20301", seriesUid: "2.25.20302", instanceUid: "2.25.203.2" };

  function inventory(pages: Array<Array<Record<string, unknown>>>) {
    const staged: Array<{ identity: { instanceUid: string }; body: ArrayBuffer }> = [];
    const requested: Array<{ instanceUid: string }> = [];
    const offsets: number[] = [];
    const controller = new AbortController();
    const body = new Uint8Array([7, 8, 9]).buffer;
    const source = {
      identity, boundary: "remote-slices", body,
      provider: {
        searchVolumeInstances: (_study: string, _series: string, options: { offset: number }) => {
          offsets.push(options.offset);
          return Promise.resolve({ rows: pages.shift() ?? [] });
        },
        retrieveVolumeSlices: async (identities: Array<{ instanceUid: string }>, _signal: AbortSignal,
          stage: (slice: { identity: unknown; body: ArrayBuffer; boundary: string }) => Promise<void>) => {
          requested.push(...identities);
          for (const identity of identities) await stage({ identity, body: body.slice(0), boundary: "remote-slices" });
        },
      },
    };
    const cohort = { source, controller, cells: new Map(), selectedIndex: null, ready: false };
    const p = page(["volumeFetchRemoteCohort", "volumeRetrieveRemoteCohort"], {
      volumeStageRemoteSlice: (_cohort: unknown, slice: typeof staged[number]) => {
        staged.push(slice);
        return Promise.resolve();
      },
    });
    return { p, cohort, staged, requested, offsets, body };
  }

  it("captures terminal pagination and stable source order without fetching the selected instance twice", async () => {
    const observation = inventory([
      [{ instanceUid: "2.25.203.3" }, { instanceUid: identity.instanceUid }],
      [{ instanceUid: "2.25.203.1" }], [],
    ]);
    await observation.p.call("volumeFetchRemoteCohort", observation.cohort);
    expect(observation.offsets).toEqual([0, 2, 3]);
    expect(observation.cohort.selectedIndex).toBe(1);
    expect(observation.requested.map(row => row.instanceUid)).toEqual(["2.25.203.1", "2.25.203.3"]);
    expect(observation.staged).toHaveLength(3);
    const selected = observation.staged.at(0);
    if (!selected) throw new Error("selected slice was not staged");
    expect(selected.body).not.toBe(observation.body);
    expect(new Uint8Array(selected.body)).toEqual(new Uint8Array(observation.body));
    expect(observation.cohort.ready).toBe(true);
  });

  it.each([
    { name: "repeated page", pages: [[{ instanceUid: identity.instanceUid }], [{ instanceUid: identity.instanceUid }]] },
    { name: "missing displayed SOP", pages: [[{ instanceUid: "2.25.203.1" }, { instanceUid: "2.25.203.3" }], []] },
    { name: "wrong parent study", pages: [[{ instanceUid: identity.instanceUid, returnedStudyUid: "2.25.999" }]] },
    { name: "wrong parent series", pages: [[{ instanceUid: identity.instanceUid, returnedSeriesUid: "2.25.999" }]] },
    { name: "more than 2048 unique instances", pages: [Array.from({ length: 2049 }, (_, index) => ({ instanceUid: `2.25.203.${index}` }))] },
  ])("refuses $name before staging or fetching missing slices", async ({ pages }) => {
    const observation = inventory(pages);
    await expect(observation.p.call("volumeFetchRemoteCohort", observation.cohort)).rejects.toHaveProperty("refusal");
    expect(observation.staged).toEqual([]);
    expect(observation.requested).toEqual([]);
    expect(observation.cohort.ready).toBe(false);
  });

  it.each(["displayed", "selected"])("names the %s image in a single-slice refusal without staging", async (kind) => {
    const observation = inventory([[{ instanceUid: identity.instanceUid }], []]);
    const source = { ...observation.cohort.source, body: kind === "displayed" ? observation.body : undefined };
    const cohort = { ...observation.cohort, source };
    const route = kind === "displayed" ? "volumeFetchRemoteCohort" : "volumeRetrieveRemoteCohort";
    await expect(observation.p.call(route, cohort)).rejects.toEqual({
      refusal: `The DICOMweb series needs at least two slices including the ${kind} image.`,
    });
    expect(observation.offsets).toEqual([0, 1]);
    expect(observation.staged).toEqual([]);
    expect(observation.requested).toEqual([]);
    expect(cohort.ready).toBe(false);
  });

  it("ends the previous local MPR before activating a remote stack in the same cell", () => {
    const canvas = { style: {} };
    const source = {};
    const vp = {
      cell: 0, mprMode: "axial" as string | null, remoteDisplayed: false,
      zoomMode: "fit", dom: {
        cell: { clientWidth: 200, clientHeight: 150 },
        remoteWrap: { children: [canvas], hidden: true },
      },
    };
    let released = 0;
    const owner = { spawn: 1, vp, sourceKind: 0, frames: 1, volumeSource: source, epoch: 0 };
    const p = page(["showRemoteFrame", "mprCell", "remoteOwnerAt", "remoteStillOwner"], {
      remoteOwners: new Map(), remoteDisplayTarget: { owner }, remoteEpoch: 0,
      remotePairs: new Map([[1, { canvas, owner }]]), activeCell: -1,
      volumeLeaveCell: (cell: typeof vp) => { released += 1; cell.mprMode = null; },
      syncVolumeBar: () => undefined, scheduleLink: () => undefined,
      syncChecksBadge: () => undefined, remotePrepareActivation: () => undefined,
      syncCineLine: () => undefined,
      document: { getElementById: () => ({ hidden: false }) },
      positionRemotePanel: () => undefined, remoteSyncViewportChrome: () => undefined,
      remoteState: () => undefined, remoteIccNotice: () => "",
      paintOverlays: () => undefined, paintEdges: () => undefined,
      clearLine: () => undefined, remoteSyncActions: () => undefined,
    });
    p.call("showRemoteFrame", vp, owner);
    expect(released).toBe(1);
    expect(vp.mprMode).toBeNull();
    expect(vp.remoteDisplayed).toBe(true);
    // An ordinary repaint of the same remote owner releases no other hold.
    p.call("showRemoteFrame", vp, owner);
    expect(released).toBe(1);
  });

  it("keeps the remote stack visible until the matching first presented plane", () => {
    const vp = {
      cell: 0, mprMode: "axial", mprGeneration: 3, mprResidency: 7,
      mprRemote: { shown: false }, mprFacts: null, mprEntryWindow: null,
      mprShownSnap: null, mprDrawnSlab: false, mprDrawnThickness: 0,
      dom: { remoteWrap: { hidden: false } },
    };
    let synced = 0;
    const p = page(["volumePlaneReply", "volumeEvents", "mprCell", "volumeModeWire", "volumeWindowFnName"], {
      viewports: [vp], valueState: { cell: -1 }, activeCell: -1,
      syncStage: () => { synced += 1; },
      volumeLayout: () => undefined, paintEdges: () => undefined,
      paintOverlays: () => undefined, syncVolumeBar: () => undefined,
      volumeSchedule: () => undefined,
    });
    const drawn = { mode: "axial", index: 2, horizontal: 0, vertical: 0, thickness: 0, seq: 1 };
    p.call("volumePlaneReply", vp, 3, drawn, {
      ok: true, residencyId: 7, width: 48, height: 32,
      columnMm: 1.5, rowMm: 2, windowCentre: 40, windowWidth: 400,
    });
    expect(vp.mprRemote.shown).toBe(false);
    expect(vp.dom.remoteWrap.hidden).toBe(false);
    const presented = { kind: "presented", viewport: 0, residency: 7,
      mode: 1, index: 2, horizontal: 0, vertical: 0, slabThickness: 0 };
    p.call("volumeEvents", [{ ...presented, residency: 6 }, { ...presented, index: 1 }]);
    expect(vp.mprRemote.shown).toBe(false);
    p.call("volumeEvents", [presented]);
    expect(vp.mprRemote.shown).toBe(true);
    expect(vp.dom.remoteWrap.hidden).toBe(true);
    expect(synced).toBe(1);
    p.call("volumeEvents", [presented]);
    expect(synced).toBe(1);
  });

  it.each(["volumePlaneReply", "volumeSlabReply"])(
    "%s leaves a newer remote opening eligible after an older refusal",
    (callback) => {
      const remote = { shown: false, cohort: {} };
      const acquired = { hidden: false };
      const vp = {
        cell: 0, mprMode: "axial" as string | null, mprGeneration: 3, mprSendSeq: 2,
        mprResidency: 7, mprRemote: remote as typeof remote | null, dom: { remoteWrap: acquired },
      };
      const refusals: unknown[] = [];
      const p = page([callback, "mprCell", "volumeEvents", "volumeModeWire", "volumeWindowFnName"], {
        activeCell: -1, viewports: [vp], valueState: { cell: -1 },
        volumeLeaveCell: (cell: typeof vp) => { cell.mprRemote = null; cell.mprMode = null; },
        volumeRefuseSentence: (reply: unknown) => { refusals.push(reply); },
        volumeRefusalRestore: () => undefined,
        syncStage: () => undefined, volumeLayout: () => undefined,
        paintEdges: () => undefined, paintOverlays: () => undefined,
        syncVolumeBar: () => undefined, volumeSchedule: () => undefined,
      });
      const refused = { ok: false, name: "out-of-bounds" };
      p.call(callback, vp, 3, { seq: 1 }, refused);
      expect(vp.mprRemote).toBe(remote);
      expect(vp.mprMode).toBe("axial");
      expect(acquired.hidden).toBe(false);
      expect(refusals).toEqual([]);

      const thickness = callback === "volumeSlabReply" ? 10 : 0;
      p.call(callback, vp, 3, { mode: "axial", index: 2, seq: 2, horizontal: 0, vertical: 0, thickness },
        { ok: true, residencyId: 7, width: 48, height: 32, windowCentre: 40, windowWidth: 400 });
      p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 7,
        mode: 1, index: 2, horizontal: 0, vertical: 0, slabThickness: thickness }]);
      expect(remote.shown).toBe(true);
      expect(acquired.hidden).toBe(true);

      const opening = { ...vp, mprRemote: { shown: false, cohort: {} }, dom: { remoteWrap: { hidden: false } } };
      p.call(callback, opening, 3, { seq: 2 }, refused);
      expect(opening.mprRemote).toBeNull();
      expect(opening.mprMode).toBeNull();
      expect(opening.dom.remoteWrap.hidden).toBe(false);
      expect(refusals).toEqual([refused]);
    },
  );

  it("restores the active remote scrubber when its requested slab is refused", () => {
    const scrubber = { value: "0", max: "31", disabled: false };
    const counter = { textContent: "9 / 32 plane" };
    const snapshot = { mode: "sagittal", index: 8, horizontal: 0, vertical: 0, thickness: 10,
      blend: 0, facts: {}, rotation: 0 };
    const vp = {
      cell: 1, mprGeneration: 3, mprSendSeq: 2, mprResidency: 7, mprRemote: { shown: true },
      mprExtents: [32, 32, 5], mprMode: "sagittal", mprIndex: 0, viewIndex: 0, mprShownSnap: snapshot,
    };
    const p = page(["volumeSlabReply", "volumeRefusalRestore", "syncRemoteMprScrubber",
      "volumeAxisExtent", "volumeModeWire", "mprCell"], {
      activeCell: 1, scrubber, counter, volumeLayout: () => undefined, paintEdges: () => undefined,
      paintOverlays: () => undefined, syncVolumeBar: () => undefined, volumeRefuseSentence: () => undefined,
    });

    p.call("volumeSlabReply", vp, 3, { seq: 2 }, { ok: false, name: "slab-incomplete" });
    expect(vp.mprIndex).toBe(8);
    expect(vp.mprShownSnap).toBe(snapshot);
    expect(scrubber).toEqual({ value: "8", max: "31", disabled: false });
    expect(counter.textContent).toBe("9 / 32 plane");
  });

  it("names a local-series replacement refusal while preserving shown remote MPR", () => {
    const notices: string[] = [];
    const vp = { remoteDisplayed: true, mprRemote: { shown: true }, mprMode: "axial", mprResidency: 7, seriesKey: "old-local" };
    const p = page(["loadSeries", "remoteOwns"], {
      remoteState: (notice: string) => { notices.push(notice); },
      remoteSyncViewportChrome: () => undefined,
      seriesByKey: { get: () => { throw new Error("a refused replacement must not look up local series"); } },
    });
    p.call("loadSeries", vp, "new-local");
    expect(notices).toEqual(["Show local before opening a local series."]);
    expect(vp).toMatchObject({ remoteDisplayed: true, mprMode: "axial", mprResidency: 7, seriesKey: "old-local" });
  });

  it("admits the MPR preset layout only for the displayed remote source", () => {
    const source = {};
    const remote = { remoteDisplayed: true, remoteMprSource: source };
    let refusals = 0;
    const p = page(["setLayout"], {
      viewports: [remote], remoteOwns: () => true,
      remoteLocalAction: () => { refusals += 1; return false; },
      remoteDisplayTarget: null, MAX_SIDE: 3, layout: {},
      clamp: (value: number, low: number, high: number) => Math.min(high, Math.max(low, value)),
      ensureViewport: () => { throw new Error("layout admission reached"); },
    });
    expect(() => p.call("setLayout", 3, 1, source)).toThrow("layout admission reached");
    expect(refusals).toBe(0);
    expect(() => p.call("setLayout", 3, 1, {})).not.toThrow();
    expect(refusals).toBe(1);
    expect(() => p.call("setLayout", 3, 1)).not.toThrow();
    expect(refusals).toBe(2);
  });

  it("gives remote cohorts distinct numeric identities without retaining their encoded sources in the ID map", () => {
    const sourceA = { body: new ArrayBuffer(4) };
    const sourceB = { body: new ArrayBuffer(4) };
    const a = { mprRemote: { source: sourceA, cohort: null } };
    const b = { mprRemote: { source: sourceB, cohort: null } };
    const p = page(["volumeStageRemote", "volumeRemoteCohorts", "volumeSeriesId", "volumeSeriesIds"], {
      volumeFetchRemoteCohort: () => new Promise<void>(() => undefined),
    });
    const localId = p.call("volumeSeriesId", "local-series");
    p.call("volumeStageRemote", a, 1);
    p.call("volumeStageRemote", b, 1);
    const cohorts = p.context.volumeRemoteCohorts as Map<unknown, { series: number }>;
    expect(new Set([localId, cohorts.get(sourceA)?.series, cohorts.get(sourceB)?.series]).size).toBe(3);
    expect([...((p.context.volumeSeriesIds as Map<unknown, number>).keys())]).toEqual(["local-series"]);
    expect(p.call("volumeSeriesId", "local-series")).toBe(localId);
  });

  it("keeps a shared cohort alive until the last waiting cell leaves", () => {
    const sent: Array<Record<string, unknown>> = [];
    const source = {};
    const a = { mprRemote: null as unknown };
    const b = { mprRemote: null as unknown };
    const cohort = { source, series: 31, controller: new AbortController(), cells: new Map([[a, 1], [b, 2]]) };
    a.mprRemote = { cohort };
    b.mprRemote = { cohort };
    const p = page(["volumeDetachRemote", "volumeNextId", "volumeRemoteCohorts"], {
      volumeSend: (message: Record<string, unknown>) => { sent.push(message); },
    });
    (p.context.volumeRemoteCohorts as Map<unknown, unknown>).set(source, cohort);
    p.call("volumeDetachRemote", a);
    expect(cohort.controller.signal.aborted).toBe(false);
    expect(sent).toEqual([]);
    p.call("volumeDetachRemote", b);
    expect(cohort.controller.signal.aborted).toBe(true);
    expect(sent).toMatchObject([{ kind: "remote-discard", series: 31 }]);
    expect((p.context.volumeRemoteCohorts as Map<unknown, unknown>).size).toBe(0);
  });
});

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

  it("maps the wire codes back to the window function tokens, D9's reply", () => {
    const p = page(["volumeWindowFnName"]);
    expect(p.call("volumeWindowFnName", 0)).toBe("LINEAR");
    expect(p.call("volumeWindowFnName", 1)).toBe("LINEAR_EXACT");
    expect(p.call("volumeWindowFnName", 2)).toBe("SIGMOID");
    expect(p.call("volumeWindowFnName", 9)).toBe("LINEAR");
    expect(p.call("volumeWindowFnName", undefined)).toBe("LINEAR");
  });

  it("derives the plane's display aspect from the facts' millimetre steps", () => {
    const p = page(["volumeAspect", "SQUARE_ASPECT"], { SQUARE_ASPECT: { x: 1, y: 1 } });
    expect(p.call("volumeAspect", { columnMm: 1.6, rowMm: 0.8 })).toEqual({ x: 2, y: 1 });
    expect(p.call("volumeAspect", { columnMm: 0.8, rowMm: 0.8 })).toEqual({ x: 1, y: 1 });
    expect(p.call("volumeAspect", { columnMm: 0, rowMm: 0.8 })).toEqual({ x: 1, y: 1 });
    expect(p.call("volumeAspect", null)).toEqual({ x: 1, y: 1 });
  });

  it("stages each drawable slice at its dense position over the staged images", () => {
    // N1: an image the volume route cannot stage is left out before the
    // positions are numbered, so the positions are exactly 0..staged-1 and
    // construct never sees a gap.
    const p = page(["volumeStagePlan"]);
    const dicom = { video: null };
    const video = { video: { source: null } };
    const plain = [{ file: "a" }, { file: "b" }, { file: "c" }];
    expect(p.call("volumeStagePlan", { images: plain })).toEqual([
      { instance: 0, stack: 0 },
      { instance: 1, stack: 1 },
      { instance: 2, stack: 2 },
    ]);
    expect(p.call("volumeStagePlan", { images: [video, dicom, dicom] })).toEqual([
      { instance: 1, stack: 0 },
      { instance: 2, stack: 1 },
    ]);
    expect(p.call("volumeStagePlan", { images: [] })).toEqual([]);
  });

  it("finds one image's dense staged position, the nearest staged image standing in", () => {
    const p = page(["volumeStagedPosition", "volumeStagePlan"]);
    const video = { video: { source: null } };
    const dicom = { file: "a" };
    const series = { images: [video, dicom, dicom, dicom] };
    expect(p.call("volumeStagedPosition", series, 2)).toBe(1);
    expect(p.call("volumeStagedPosition", series, 3)).toBe(2);
    // An image with no staged position of its own stands on the nearest
    // staged image at or before it.
    expect(p.call("volumeStagedPosition", series, 1)).toBe(0);
    expect(p.call("volumeStagedPosition", series, 0)).toBe(0);
    expect(p.call("volumeStagedPosition", { images: [] }, 0)).toBeNull();
  });

  it("reads each named plane's still axis extent from the construct reply", () => {
    // D8: sagittal over the columns, coronal over the rows, axial and
    // acquired over the slices, learned from the reply, never computed.
    const p = page(["volumeAxisExtent"]);
    const extents = [48, 32, 20];
    expect(p.call("volumeAxisExtent", "sagittal", extents)).toBe(48);
    expect(p.call("volumeAxisExtent", "coronal", extents)).toBe(32);
    expect(p.call("volumeAxisExtent", "axial", extents)).toBe(20);
    expect(p.call("volumeAxisExtent", "acquired", extents)).toBe(20);
    expect(p.call("volumeAxisExtent", "oblique", extents)).toBeNull();
    expect(p.call("volumeAxisExtent", "sagittal", null)).toBeNull();
    expect(p.call("volumeAxisExtent", "sagittal", [48, 32])).toBeNull();
  });

  it("starts a named plane at its axis centre and the acquired plane at the cell's image", () => {
    // D8's entry ruling: the sagittal plane of a volume wider than the
    // slice count starts at floor(48 / 2) = 24, a position the slice count
    // could never name, and the acquired plane starts at the dense staged
    // position of the image the cell left the stack with.
    const dicom = { file: "a" };
    const video = { video: { source: null } };
    const series = { key: "s1", images: [dicom, video, dicom, dicom, dicom] };
    const p = page(
      ["volumeStartIndex", "volumeStagePlan", "volumeStagedPosition", "volumeAxisExtent"],
      { seriesOf: (vp: unknown) => (vp as { __series: unknown }).__series, positions: new Map() },
    );
    const sagittal = {
      mprMode: "sagittal", mprExtents: [48, 32, 20], mprPendingStart: true,
      mprIndex: 0, viewIndex: 3, __series: series,
    };
    p.call("volumeStartIndex", sagittal);
    expect(sagittal.mprIndex).toBe(24);
    expect(sagittal.viewIndex).toBe(24);
    expect(sagittal.mprPendingStart).toBe(false);
    const acquired = {
      mprMode: "acquired", mprExtents: [48, 32, 20], mprPendingStart: true,
      mprIndex: 0, mprStackIndex: 3, viewIndex: 3, __series: series,
    };
    p.call("volumeStartIndex", acquired);
    expect(acquired.mprIndex).toBe(2);
    expect(acquired.viewIndex).toBe(3);
  });

  it("moves a sagittal plane to index 25 on a volume wider than 25 slices", () => {
    // D8: the still index is never wrapped by the slice count. A 20-slice
    // series whose volume is 48 columns wide reaches sagittal position 25.
    const images = Array.from({ length: 20 }, (_, at) => ({ file: "f" + at }));
    const series = { key: "s1", images };
    const sent: Array<Record<string, unknown>> = [];
    const p = page(
      [
        "showIndex", "mprCell", "volumeStagePlan", "volumeStagedPosition",
        "volumeAxisExtent",
      ],
      {
        remoteOwns: () => false,
        seriesOf: (vp: unknown) => (vp as { __series: unknown }).__series,
        positions: new Map(),
        volumePrepareCell: () => undefined,
        volumeSchedule: () => undefined,
        volumeSpawn: 1,
      },
    );
    const vp = {
      mprMode: "sagittal", mprExtents: [48, 32, 20], mprIndex: 0, viewIndex: 0,
      mprSeriesKey: "s1", seriesKey: "s1", mprPlaneDirty: false, __series: series,
    };
    void p.call("showIndex", vp, 25);
    expect(vp.mprIndex).toBe(25);
    expect(vp.viewIndex).toBe(25);
    expect(vp.mprPlaneDirty).toBe(true);
    expect(sent).toHaveLength(0);
  });

  it("sends the CSS box and the device scale separately at a device scale of 2", () => {
    // D3: the bind and resize exports take CSS width, CSS height and dpr,
    // so a 968 by 645 CSS frame at scale 2 sends 968 and 645 with 2, not
    // the device extent squared again.
    const sent: Array<Record<string, unknown>> = [];
    const p = page(
      ["volumeLayout", "volumeAspect", "volumeSendResize", "volumeNextId", "rotatedExtents"],
      {
        window: { devicePixelRatio: 2 },
        SQUARE_ASPECT: { x: 1, y: 1 },
        leavePointerFor: () => undefined,
        volumeSchedule: () => undefined,
        volumeSend: (_message: unknown, _transfer: unknown, onReply: unknown) => {
          sent.push(_message as Record<string, unknown>);
          void onReply;
          return true;
        },
      },
    );
    const canvas = { style: {} as Record<string, string> };
    const vp: Record<string, unknown> = {
      mprCanvas: canvas,
      mprFacts: null,
      // The page's own viewport record always carries the stage rotation,
      // 0 on a cell that never turned.
      rotation: 0,
      mprSentWidth: 968, mprSentHeight: 645, mprSentDpr: 2,
      mprResizeDirty: false,
      // D9: the plane box follows the cell's own box, so the stub is the
      // cell's.
      dom: { cell: { getBoundingClientRect: () => ({ width: 968, height: 645 }) } },
    };
    // No facts yet: the box fills the cell and no resize goes out.
    p.call("volumeLayout", vp);
    expect(vp.mprResizeDirty).toBe(false);
    // The facts' aspect sizes the box in CSS pixels, and the sent extent
    // follows the box, still CSS plus the ratio: 363 and 2, never 726.
    vp.mprFacts = { width: 4, height: 3, columnMm: 1.6, rowMm: 0.8 };
    p.call("volumeLayout", vp);
    expect(vp.mprSentWidth).toBe(968);
    expect(vp.mprSentHeight).toBe(363);
    expect(vp.mprSentDpr).toBe(2);
    expect(vp.mprResizeDirty).toBe(true);
    p.call("volumeSendResize", vp);
    expect(sent[0]).toMatchObject({ kind: "resize", width: 968, height: 363, dpr: 2 });
  });

  it("hides a lost fractional resize until a matching retry presents its retained position", () => {
    type Reply = { ok: boolean; name?: string };
    const replies: Array<(reply: Reply) => void> = [];
    const syncBar = vi.fn();
    const clearPointer = vi.fn();
    const refuse = vi.fn();
    const scrubber = { disabled: false, max: "0", value: "0" };
    const counter = { textContent: "" };
    const p = page(["volumeSendResize", "volumeResizeAvailability", "volumeNextId", "syncRemoteMprScrubber", "volumeAxisExtent"], {
      activeCell: 0, scrubber, counter, mprCell: () => true,
      volumeSend: (_message: unknown, _transfer: unknown, reply: (reply: Reply) => void) => {
        replies.push(reply);
      },
      syncVolumeBar: syncBar,
      leavePointerFor: clearPointer,
      volumeRefuseSentence: refuse,
    });
    const acquired = { spatialIndex: 0.5, slicePositionMm: 5, origin: [11, 13, 5] };
    const stamp = { mode: 5, index: 0.5 };
    const canvas = { style: { visibility: "" } };
    const vp = {
      cell: 0, mprGeneration: 1, mprSentWidth: 250, mprSentHeight: 200, mprSentDpr: 1,
      mprShownSnap: { mode: "acquired", index: 1, acquired }, mprShownStamp: stamp, mprCanvas: canvas,
      mprPublicationReplyId: 0, mprResizeUnavailable: false,
      mprRemote: { shown: true }, mprExtents: [2, 2, 3],
    };
    p.call("syncRemoteMprScrubber", vp);
    expect(counter.textContent).toBe("2 / 3 plane");
    const heldScrubber = { ...scrubber };
    p.call("volumeSendResize", vp);
    replies.shift()?.({ ok: false, name: "graph-refused" });
    expect(canvas.style.visibility).toBe("");
    expect(vp.mprShownStamp).toEqual(stamp);
    expect(syncBar).not.toHaveBeenCalled();

    Object.assign(vp, { mprSentWidth: 250, mprSentHeight: 200, mprSentDpr: 1 });
    p.call("volumeSendResize", vp);
    p.call("volumeSendResize", vp);
    const lateReply = replies.shift();
    replies.shift()?.({ ok: false, name: "fractional-resize-unpresented" });
    lateReply?.({ ok: true });
    expect(canvas.style.visibility).toBe("hidden");
    expect(vp.mprResizeUnavailable).toBe(true);
    expect(vp.mprShownStamp).toBeNull();
    expect(vp.mprShownSnap).toEqual({ mode: "acquired", index: 1, acquired });
    expect(counter.textContent).toBe("MPR plane unavailable.");
    expect(scrubber).toEqual(heldScrubber);
    p.call("syncRemoteMprScrubber", vp);
    expect(counter.textContent).toBe("MPR plane unavailable.");
    expect([vp.mprSentWidth, vp.mprSentHeight, vp.mprSentDpr]).toEqual([0, 0, 0]);
    expect(clearPointer).toHaveBeenCalledOnce();
    expect(syncBar).toHaveBeenCalledOnce();
    expect(refuse).toHaveBeenLastCalledWith({ ok: false, name: "fractional-resize-unpresented" });

    Object.assign(vp, { mprSentWidth: 250, mprSentHeight: 200, mprSentDpr: 1 });
    p.call("volumeSendResize", vp);
    p.call("volumeSendResize", vp);
    const lateRefusal = replies.shift();
    replies.shift()?.({ ok: true });
    lateRefusal?.({ ok: false, name: "fractional-resize-unpresented" });
    expect(canvas.style.visibility).toBe("");
    expect(vp.mprResizeUnavailable).toBe(false);
    expect(vp.mprShownStamp).toEqual(stamp);
    expect(counter.textContent).toBe("2 / 3 plane");
    expect(scrubber).toEqual(heldScrubber);
    expect(syncBar).toHaveBeenCalledTimes(2);
  });

  it("restores a lost fractional canvas only on the exact addressed window presentation", () => {
    type WindowReply = Record<string, unknown>;
    const pending: Array<{ id: number; reply: (reply: WindowReply) => void }> = [];
    const refresh = vi.fn();
    const p = page(["volumeSendWindow", "volumeResizeAvailability", "volumeNextId", "volumeWindowMessage", "volumeWindowFnWire"], {
      activeCell: 0, paintOverlays: vi.fn(), syncVolumeBar: refresh, syncRemoteMprScrubber: vi.fn(),
      volumeSend: (message: { id: number }, _transfer: unknown, reply: (reply: WindowReply) => void) => {
        pending.push({ id: message.id, reply });
      },
    });
    const acquired = { spatialIndex: 0.5, slicePositionMm: 5, origin: [11, 13, 5] };
    const canvas = { style: { visibility: "hidden" } };
    const vp = {
      cell: 0, mprGeneration: 1, mprResidency: 7, mprPublicationReplyId: 0, mprResizeUnavailable: true,
      mprShownSnap: { acquired }, mprShownStamp: null, mprWindow: { center: 101, width: 29, fn: "LINEAR" },
      mprCanvas: canvas, mprRemote: { cohort: { series: 5 }, shown: true },
    };
    const send = () => {
      p.call("volumeSendWindow", vp);
      const request = pending.shift();
      if (!request) throw new Error("the window did not post");
      return request;
    };
    const offer = (request: ReturnType<typeof send>, patch: WindowReply) => {
      request.reply({ id: request.id, ok: true, generation: 1, viewport: 0, residencyId: 7, acquired, ...patch });
    };
    const stale = send();
    vp.mprPublicationReplyId = stale.id + 1;
    offer(stale, {});
    offer(send(), { acquired: undefined });
    offer(send(), { residencyId: 8 });
    offer(send(), { generation: 2 });
    offer(send(), { acquired: { ...acquired, origin: [11, 13, 8] } });
    expect(vp.mprResizeUnavailable).toBe(true);
    expect(canvas.style.visibility).toBe("hidden");
    expect(refresh).not.toHaveBeenCalled();
    const valid = send();
    offer(valid, {});
    expect(vp.mprPublicationReplyId).toBe(valid.id);
    expect(vp.mprResizeUnavailable).toBe(false);
    expect(vp.mprShownStamp).toEqual({ mode: 5, index: 0.5 });
    expect(canvas.style.visibility).toBe("");
    expect(refresh).toHaveBeenCalledOnce();
  });

  it("fits a quarter-turned non-square plane through the turned extents", () => {
    // D1, review pass 2: the fit goes through rotatedExtents the way the
    // stack route's fitScale does, so a quarter turn of a non-square plane
    // stays whole in its cell. Hand computation: the facts give a shown
    // grid 8 by 3 (width 4 over column 1.6, height 3 over row 0.8) in a
    // 968 by 645 cell. At 90 degrees the turned extents are 3 by 8, so the
    // fit is min(968 / 3, 645 / 8) = 80.625, and the unturned box is
    // floor(8 * 80.625) = 645 by floor(3 * 80.625) = 241, whose own turn
    // lays the 241 side across and stays inside the cell.
    const sent: Array<Record<string, unknown>> = [];
    const p = page(
      ["volumeLayout", "volumeAspect", "volumeSendResize", "volumeNextId", "rotatedExtents"],
      {
        window: { devicePixelRatio: 2 },
        SQUARE_ASPECT: { x: 1, y: 1 },
        leavePointerFor: () => undefined,
        volumeSchedule: () => undefined,
        volumeSend: (_message: unknown, _transfer: unknown, onReply: unknown) => {
          sent.push(_message as Record<string, unknown>);
          void onReply;
          return true;
        },
      },
    );
    const vp: Record<string, unknown> = {
      mprCanvas: { style: {} as Record<string, string> },
      mprFacts: { width: 4, height: 3, columnMm: 1.6, rowMm: 0.8 },
      rotation: 90,
      mprResizeDirty: false,
      dom: { cell: { getBoundingClientRect: () => ({ width: 968, height: 645 }) } },
    };
    p.call("volumeLayout", vp);
    expect(vp.mprSentWidth).toBe(645);
    expect(vp.mprSentHeight).toBe(241);
    expect(vp.mprSentDpr).toBe(2);
    expect(vp.mprResizeDirty).toBe(true);
    p.call("volumeSendResize", vp);
    expect(sent[0]).toMatchObject({ kind: "resize", width: 645, height: 241, dpr: 2 });
  });

  it("paints an MPR cell's edge letters from the plane's own facts", () => {
    // D4: the sagittal facts say A, P, H, F, so the edges read A and P at
    // the left and right and H and F at the top and bottom, never the
    // acquired frame's R and L.
    const p = page(
      ["paintEdges", "assignEdge", "mprCell"],
      { remoteOwns: () => false, showLetters: true, turnedOrFlipped: () => false },
    );
    const edge = () => ({ hidden: true, textContent: "" });
    const vp = {
      mprMode: "sagittal",
      mprFacts: { letters: ["A", "P", "H", "F"] } as { letters: string[] } | null,
      shownFacts: { left: "R", right: "L", top: "A", bottom: "P" },
      tileMode: false,
      rotation: 0,
      dom: { edges: { left: edge(), right: edge(), top: edge(), bottom: edge() } },
    };
    p.call("paintEdges", vp);
    expect(vp.dom.edges.left).toMatchObject({ hidden: false, textContent: "A" });
    expect(vp.dom.edges.right).toMatchObject({ hidden: false, textContent: "P" });
    expect(vp.dom.edges.top).toMatchObject({ hidden: false, textContent: "H" });
    expect(vp.dom.edges.bottom).toMatchObject({ hidden: false, textContent: "F" });
    // No facts yet, no letters.
    vp.mprFacts = null;
    p.call("paintEdges", vp);
    expect(vp.dom.edges.left.hidden).toBe(true);
    // D2, review pass 1: a turned plane's edge nodes do not turn with the
    // picture, so the letters hide for any non-zero turn, the stack
    // branch's own rule, and return at 0.
    vp.mprFacts = { letters: ["A", "P", "H", "F"] };
    vp.rotation = 180;
    p.call("paintEdges", vp);
    expect(vp.dom.edges.left.hidden).toBe(true);
    vp.rotation = 0;
    p.call("paintEdges", vp);
    expect(vp.dom.edges.left).toMatchObject({ hidden: false, textContent: "A" });
  });

  it("hides an MPR cell's scale bar, the acquired frame's calibration", () => {
    // D4: the 10 mm bar beside a plane is the stack's.
    const p = page(
      ["paintScale", "mprCell"],
      { remoteOwns: () => false, showCorners: true, displayedImage: () => ({ info: {} }) },
    );
    const vp = {
      mprMode: "coronal",
      shownFacts: { calibrationColumn: 4, calibrationSource: "detector" },
      scale: 2,
      aspectX: 1,
      tileMode: false,
      dom: {
        scale: { hidden: false },
        scaleLabel: { textContent: "" },
        scaleLine: { style: {} },
        stage: { hidden: false },
        cell: { clientWidth: 800 },
      },
    };
    p.call("paintScale", vp);
    expect(vp.dom.scale.hidden).toBe(true);
  });

  it("hides the interpolation control on an MPR cell, whose plane the worker draws", () => {
    // F-246's control acts on the stack route's draw. On an F-203 MPR cell
    // the volume worker draws the plane, so the control hides even though
    // the cell still holds a stack image.
    const p = page(
      ["updateInterpControl", "setViewerSelect", "mprCell"],
      {
        remoteOwns: () => false,
        remoteOwnerAt: () => null,
        currentImage: () => ({ info: {} }),
      },
    );
    const control = () => ({
      interp: { hidden: false },
      interpSelect: { value: "0" },
    });
    const mpr = { mprMode: "axial", interpolation: 0, dom: control() };
    p.call("updateInterpControl", mpr);
    expect(mpr.dom.interp.hidden).toBe(true);
    const stack = { mprMode: null, interpolation: 0, dom: control() };
    p.call("updateInterpControl", stack);
    expect(stack.dom.interp.hidden).toBe(false);
  });

  it("paints an MPR cell's corners from the window the plane was drawn under", () => {
    // D4 and D9: the per-frame corner lines hide, and the bottom right
    // corner names the applied window the facts reply adopted.
    const p = page(
      ["paintOverlays", "assignText", "mprCell", "cursorPendingPaint", "cursorPending"],
      {
        remoteOwns: () => false,
        // F-246's interpolation control, merged in from the sprint: its own
        // MPR behaviour has the row below.
        updateInterpControl: () => undefined,
        showCorners: true,
        displayedImage: () => null,
        paintScale: () => undefined,
        windowInfo: () => ({ presets: [] }),
      },
    );
    const corner = () => ({ hidden: true, textContent: "" });
    const vp = {
      mprMode: "axial",
      mprWindow: { center: 40, width: 400, fn: "LINEAR" },
      activePreset: null,
      dom: { corners: { tl: corner(), tr: corner(), bl: corner(), br: corner() } },
    };
    p.call("paintOverlays", vp);
    expect(vp.dom.corners.tl).toMatchObject({ hidden: false, textContent: "" });
    expect(vp.dom.corners.tr).toMatchObject({ hidden: false, textContent: "" });
    expect(vp.dom.corners.bl).toMatchObject({ hidden: false, textContent: "" });
    expect(vp.dom.corners.br).toMatchObject({ hidden: false, textContent: "WW 400  WL 40" });
  });

  it("refuses a draw at the pointer down on an MPR cell, by name", () => {
    // D5: a Length drag on an MPR cell makes no mark, whether the tool was
    // chosen there or while the cell still showed its acquired frame.
    const p = page(
      ["onPointerDown", "viewerPickerTarget", "mprCell", "isDraw", "DRAW"],
      {
        activeViewport: () => vp,
        remoteOwns: () => false,
        viewportAt: () => vp,
        remoteLocalAction: () => true,
        displayedImage: () => ({ info: {} }),
        pointerMode: () => "length",
        // F-283 slice B's lens press handling, merged in from the sprint:
        // no lens is placed or armed in this harness.
        lensPressMode: () => "",
        // F-284's held-sculpt guard in onPointerDown: no sculpt is held here.
        sculpt: null,
        knownFunction: (fn: unknown) => (fn === "SIGMOID" ? "SIGMOID" : "LINEAR"),
        status: { textContent: "" },
        draft: null,
        dragWindow: () => ({ center: 0, width: 1, fn: "LINEAR" }),
        wrap: { setPointerCapture: () => undefined },
        stopPlay: () => undefined,
        clampedImagePoint: () => ({ x: 1, y: 1, width: 4, height: 3 }),
        noteKey: () => "k",
        SHAPES: ["contour", "rect", "ellipse", "length", "angle", "cobb", "bidirectional", "arrow", "circle", "height"],
        CLICK_SHAPES: ["spline", "livewire"],
        NAV: ["scroll", "pan", "zoom", "wl", "wlregion"],
      },
    );
    const vp = {
      mprMode: "coronal", signalDisplayed: false, tileMode: false, cell: 1,
    };
    const event = {
      button: 0, pointerId: 1, clientX: 5, clientY: 5,
      target: { closest: () => null },
      preventDefault: () => undefined,
    };
    p.call("onPointerDown", event);
    expect((p.context.status as { textContent: string }).textContent).toContain("The length tool is not available in an MPR mode");
    expect(runInContext("typeof draft === \"undefined\" || draft === null", p.context)).toBe(true);
    // A stack cell with the same press draws: the refusal names the cell's
    // own mode, not the tool everywhere.
    const stackVp = { mprMode: null, signalDisplayed: false, tileMode: false, cell: 1 };
    const p2 = page(
      ["onPointerDown", "viewerPickerTarget", "mprCell", "isDraw", "DRAW"],
      {
        activeViewport: () => stackVp,
        remoteOwns: () => false,
        viewportAt: () => stackVp,
        remoteLocalAction: () => true,
        displayedImage: () => ({ info: {} }),
        pointerMode: () => "length",
        // F-283 slice B's lens press handling, merged in from the sprint:
        // no lens is placed or armed in this harness.
        lensPressMode: () => "",
        // F-284's held-sculpt guard in onPointerDown: no sculpt is held here.
        sculpt: null,
        knownFunction: (fn: unknown) => (fn === "SIGMOID" ? "SIGMOID" : "LINEAR"),
        status: { textContent: "" },
        draft: null,
        dragWindow: () => ({ center: 0, width: 1, fn: "LINEAR" }),
        wrap: { setPointerCapture: () => undefined },
        stopPlay: () => undefined,
        clampedImagePoint: () => ({ x: 1, y: 1, width: 4, height: 3 }),
        noteKey: () => "k",
        SHAPES: ["contour", "rect", "ellipse", "length", "angle", "cobb", "bidirectional", "arrow", "circle", "height"],
        CLICK_SHAPES: ["spline", "livewire"],
        NAV: ["scroll", "pan", "zoom", "wl", "wlregion"],
      },
    );
    p2.call("onPointerDown", event);
    expect((p2.context.status as { textContent: string }).textContent).toBe("");
    expect(runInContext("draft && draft.kind", p2.context)).toBe("length");
  });

  it("starts a remote plane W/L drag from its applied window without a local frame window", async () => {
    const vp = { cell: 0, mprMode: "axial", remoteDisplayed: true, mprRemote: { shown: true },
      mprWindow: { center: 59, width: 400, fn: "LINEAR" }, mprWindowDirty: false };
    let scheduled = 0;
    const p = page(["onPointerDown", "viewerPickerTarget", "mprCell", "isDraw", "DRAW", "dragWindow", "knownFunction", "scheduleLive"], {
      activeViewport: () => vp, viewportAt: () => vp, remoteOwns: () => true,
      remoteLocalAction: () => true, displayedImage: () => null,
      currentWindowText: () => "", pointerMode: () => "wl", lensPressMode: () => "",
      sculpt: null, draft: null, tool: "wl", selected: null, drag: null,
      wrap: { setPointerCapture: () => undefined },
      SHAPES: [], CLICK_SHAPES: [], NAV: ["wl"], paintMarks: () => undefined,
      renderInk: () => undefined, volumeSchedule: () => { scheduled += 1; },
    });
    p.call("onPointerDown", { button: 0, pointerId: 7, clientX: 20, clientY: 30,
      target: { closest: () => null }, preventDefault: () => undefined });
    expect(runInContext("drag && [drag.originCenter, drag.originWidth]", p.context)).toEqual([59, 400]);
    await p.call("scheduleLive", vp);
    expect(vp.mprWindowDirty).toBe(true);
    expect(scheduled).toBe(1);
    Object.assign(vp, { overrideWindow: { center: 41, width: 430, fn: "LINEAR" } });
    expect(p.call("dragWindow", vp)).toEqual({ center: 41, width: 430, fn: "LINEAR" });
  });

  it("schedules the histogram on an MPR entry, leave and mode change", () => {
    // D6: the previous frame's bars must not stand beside the plane, so
    // the entry path asks the panel, whose own refusal hides them.
    let scheduled = 0;
    const p = page(
      ["volumeSetMode", "volumeEnterCell", "clearStackForVolume", "volumeLeaveCell", "mprCell", "volumeEntryRefusal",
        "clearCursor", "cursorPending", "CURSOR_OBLIQUE_WORDS", "CURSOR_EDGE_WORDS"],
      {
        setTileMode: () => undefined,
        syncStage: () => undefined,
        scheduleLink: () => undefined,
        scheduleHistogram: () => { scheduled += 1; },
        volumePrepareCell: () => undefined,
        volumeSchedule: () => undefined,
        // S1, review pass 2: the mode change re-lays the cell for the new
        // plane's unturned start, which is browser evidence here.
        volumeLayout: () => undefined,
        volumeSend: () => true,
        seriesOf: (vp: unknown) => (vp as { __series: unknown }).__series,
        positions: new Map(),
        currentImage: () => null,
        showIndex: () => undefined,
        hideFault: () => undefined,
        volumeSpawn: 1,
        // D3: the entry, the mode change and the leave repaint the MPR
        // state beside the histogram schedule.
        paintEdges: () => undefined,
        paintOverlays: () => undefined,
        volumeStagedPosition: () => null,
        volumeAxisExtent: () => null,
      },
    );
    const vp = {
      mprMode: null, mprGeneration: 0, mprResidency: 0, viewIndex: 2,
      mprStackIndex: 0, mprPendingStart: false, seriesKey: "s1",
      tileMode: false, dom: { mprWrap: { hidden: false } },
      mprPlaneDirty: false, mprWindowDirty: false, mprResizeDirty: false,
      mprProbeDirty: false, __series: { key: "s1", images: [{}] },
    };
    void p.call("volumeSetMode", vp, "sagittal");
    expect(scheduled).toBe(1);
    void p.call("volumeSetMode", vp, "coronal");
    expect(scheduled).toBe(2);
    void p.call("volumeSetMode", vp, "stack");
    expect(scheduled).toBe(3);
    expect(vp.mprMode).toBeNull();
  });

  it("refuses an MPR cell as a link target and names the drop", () => {
    // D7: no reference line from the cell's stale acquired image and no
    // linked scroll moving its plane.
    const lines: Array<number> = [];
    const sourceVp = { cell: 0, sliceInter: false, overlayGrid: false, mprMode: null };
    const mprVp = { cell: 1, sliceInter: false, overlayGrid: false, mprMode: "sagittal" };
    const p = page(
      ["linkRequest", "mprCell", "countLinkSources", "clearLinkCapSentence"],
      {
        activeViewport: () => sourceVp,
        activeCell: 0,
        remoteOwns: () => false,
        displayedImage: () => ({ seriesKey: "s1" }),
        shownViewports: () => [sourceVp, mprVp],
        LINK_SOURCES: 64,
        status: { dataset: {}, textContent: "" },
        frameUid: () => "uid",
        planeToken: () => "1\\0\\0\\0\\1\\0",
        linkList: () => "",
        FRAME_LIST_CAP: 512,
        seriesByKey: new Map([["s1", { images: [{}] }]]),
        clearLine: (vp: { cell: number }) => { lines.push(vp.cell); },
      },
    );
    const record: { dropped?: Array<{ cell: number; reason: string }> } = {};
    const request = p.call("linkRequest", record);
    expect(request).toBeNull();
    expect(record.dropped).toEqual([{ cell: 1, reason: "mpr" }]);
    expect(lines).toEqual([1]);
  });

  it("posts the series' bytes once for three preset cells over one series", async () => {
    // S1: three cells' constructs over one staged set, the bytes posted
    // once and the two later cells waiting on the same staging.
    const bytes: Array<Record<string, unknown>> = [];
    const constructs: Array<number> = [];
    const p = page(
      [
        "volumeStageSeries", "volumeConstructCell", "volumeStagePlan",
        "volumeStagedKeys", "volumeStageWaiters", "mprCell", "volumeNextId",
      ],
      {
        seriesOf: (vp: unknown) => (vp as { __series: unknown }).__series,
        volumeSeriesId: (key: string) => (key === "s1" ? 3 : 0),
        volumeSentence: () => undefined,
        volumeRefuseSentence: () => undefined,
        volumeSchedule: () => undefined,
        volumeSend: (message: Record<string, unknown>, transfer: unknown, onReply: (reply: unknown) => void) => {
          void transfer;
          if (message.kind === "bytes") {
            bytes.push(message);
            queueMicrotask(() => onReply({ ok: true }));
          } else if (message.kind === "construct") {
            constructs.push(message.viewport as number);
          }
          return true;
        },
      },
    );
    const file = () => ({ arrayBuffer: () => Promise.resolve(new ArrayBuffer(4)) });
    const series = { key: "s1", images: [{ file: file() }, { file: file() }] };
    const makeVp = (cell: number) => ({
      cell, seriesKey: "s1", mprMode: "axial", mprGeneration: 1,
      mprResidency: 0, mprExtents: null, mprEntryWindow: null,
      mprPendingStart: true, mprPlaneDirty: false, mprSeriesKey: "", __series: series,
    });
    const vpA = makeVp(0);
    const vpB = makeVp(1);
    const vpC = makeVp(2);
    // All three arrive while the first cell's bytes are still in flight,
    // the preset's own order: the two later cells wait on one staging.
    p.call("volumeStageSeries", vpA, 1);
    p.call("volumeStageSeries", vpB, 1);
    p.call("volumeStageSeries", vpC, 1);
    expect(bytes).toHaveLength(0);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(bytes).toHaveLength(2);
    expect(constructs).toEqual([0, 1, 2]);
    // Still two: the waiters never staged their own copies.
    expect(bytes).toHaveLength(2);
  });

  it("re-stages a series whose construct answers not-staged", async () => {
    // D1: leave, Stack, re-enter on a series the worker dropped after its
    // construct: the page's record is a plan, the worker's answer the
    // truth, so the construct's not-staged re-stages and constructs once.
    const bytes: Array<Record<string, unknown>> = [];
    const constructs: Array<number> = [];
    let refusals = 0;
    const p = page(
      [
        "volumeStageSeries", "volumeConstructCell", "volumeStagePlan",
        "volumeStagedKeys", "volumeStageWaiters", "mprCell", "volumeNextId",
        "volumeStartIndex", "volumeStagedPosition", "volumeAxisExtent",
      ],
      {
        seriesOf: (vp: unknown) => (vp as { __series: unknown }).__series,
        positions: new Map(),
        volumeSeriesId: (key: string) => (key === "s1" ? 3 : 0),
        volumeSentence: () => undefined,
        volumeRefuseSentence: () => undefined,
        volumeSchedule: () => undefined,
        volumeSend: (message: Record<string, unknown>, transfer: unknown, onReply: (reply: unknown) => void) => {
          void transfer;
          if (message.kind === "bytes") {
            bytes.push(message);
            queueMicrotask(() => onReply({ ok: true }));
          } else if (message.kind === "construct") {
            constructs.push(message.viewport as number);
            const refuse = refusals < 1;
            refusals += 1;
            queueMicrotask(() => onReply(refuse
              ? { ok: false, name: "not-staged" }
              : { ok: true, residencyId: 7, extents: [4, 3, 3] }));
          }
          return true;
        },
      },
    );
    const file = () => ({ arrayBuffer: () => Promise.resolve(new ArrayBuffer(4)) });
    const series = { key: "s1", images: [{ file: file() }] };
    const vp = {
      cell: 0, seriesKey: "s1", mprMode: "axial", mprGeneration: 1,
      mprResidency: 0, mprExtents: null, mprEntryWindow: null,
      mprPendingStart: true, mprPlaneDirty: false, mprSeriesKey: "", __series: series,
    };
    // The record says resident, the worker disagrees.
    (p.context.volumeStagedKeys as Map<string, string>).set("s1", "resident");
    p.call("volumeConstructCell", vp, 1);
    await new Promise((resolve) => setTimeout(resolve, 0));
    // The re-stage posted the bytes again and constructed once more.
    expect(bytes).toHaveLength(1);
    expect(constructs).toHaveLength(2);
    expect((p.context.volumeStagedKeys as Map<string, string>).get("s1")).toBe("resident");
  });

  it("constructs a resident series again without staging it twice", async () => {
    // D1's other half: re-enter on a series whose residency other cells
    // still hold. The page's resident record constructs straight off the
    // adopt path and posts no bytes a second time.
    const bytes: Array<Record<string, unknown>> = [];
    const constructs: Array<number> = [];
    const p = page(
      [
        "volumeStageSeries", "volumeConstructCell", "volumeStagePlan",
        "volumeStagedKeys", "volumeStageWaiters", "mprCell", "volumeNextId",
        "volumeStartIndex", "volumeStagedPosition", "volumeAxisExtent",
      ],
      {
        seriesOf: (vp: unknown) => (vp as { __series: unknown }).__series,
        positions: new Map(),
        volumeSeriesId: (key: string) => (key === "s1" ? 3 : 0),
        volumeSentence: () => undefined,
        volumeRefuseSentence: () => undefined,
        volumeSchedule: () => undefined,
        volumeSend: (message: Record<string, unknown>, transfer: unknown, onReply: (reply: unknown) => void) => {
          void transfer;
          if (message.kind === "bytes") {
            bytes.push(message);
            queueMicrotask(() => onReply({ ok: true }));
          } else if (message.kind === "construct") {
            constructs.push(message.viewport as number);
            queueMicrotask(() => onReply({ ok: true, residencyId: 7, extents: [4, 3, 3] }));
          }
          return true;
        },
      },
    );
    const series = { key: "s1", images: [{ file: { arrayBuffer: () => Promise.resolve(new ArrayBuffer(4)) } }] };
    const vp = {
      cell: 0, seriesKey: "s1", mprMode: "axial", mprGeneration: 1,
      mprResidency: 0, mprExtents: null, mprEntryWindow: null,
      mprPendingStart: true, mprPlaneDirty: false, mprSeriesKey: "", __series: series,
    };
    (p.context.volumeStagedKeys as Map<string, string>).set("s1", "resident");
    p.call("volumeStageSeries", vp, 1);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(bytes).toHaveLength(0);
    expect(constructs).toEqual([0]);
  });

  it("adopts the applied window from the flattened facts reply", () => {
    // D9 and S2: the facts reply is flat, and its applied window becomes
    // the cell's shown window and the residency's entry window.
    let laid = 0;
    let painted = 0;
    const p = page(
      ["volumePlaneReply", "volumeWindowFnName", "volumeModeWire", "mprCell", "volumeRefusalRestore"],
      {
        volumeLayout: () => { laid += 1; },
        volumeRefuseSentence: () => undefined,
        // D3: each accepted facts reply repaints the letters and the
        // corners beside the layout.
        paintEdges: () => { painted += 1; },
        paintOverlays: () => { painted += 1; },
        // S1 of slice 5 review pass 3: the discarded reply rides the same
        // refusal branch the worker's refusal does, whose control sync the
        // browser rows observe.
        syncVolumeBar: () => undefined,
      },
    );
    const vp = {
      mprMode: "sagittal", mprGeneration: 4, mprResidency: 7,
      mprFacts: null, mprWindow: null, mprEntryWindow: null,
      mprShownStamp: null as { mode: number; index: number } | null,
    };
    // F-252. The closure records the drawn record its plane message
    // carried, wire code 2 for sagittal from the mode table above, and the
    // accepted reply stamps what the cell shows with them.
    p.call("volumePlaneReply", vp, 4, {
      mode: "sagittal", index: 5, horizontal: 0, vertical: 0,
      thickness: 0, blend: 0, slab: false,
    }, {
      ok: true, residencyId: 7,
      width: 3, height: 3, columnMm: 0.8, rowMm: 10, absent: 0,
      letters: ["A", "P", "H", "F"],
      windowCentre: 40, windowWidth: 400, windowFunction: 1,
    });
    expect(vp.mprShownStamp).toEqual({ mode: 2, index: 5 });
    expect(vp.mprFacts).toEqual({
      width: 3, height: 3, columnMm: 0.8, rowMm: 10, absent: 0,
      letters: ["A", "P", "H", "F"],
    });
    expect(vp.mprWindow).toEqual({ center: 40, width: 400, fn: "LINEAR_EXACT" });
    expect(vp.mprEntryWindow).toEqual({ center: 40, width: 400, fn: "LINEAR_EXACT" });
    expect(laid).toBe(1);
    // The accepted facts reply repaints the edges and the corners, D3.
    expect(painted).toBe(2);
    // A reply whose residency no longer names the cell's volume is
    // discarded before use, and the stamp it would have written never
    // lands. The discard rides the refusal branch, whose one restore puts
    // the cell back on the drawn snapshot the first reply wrote, so the
    // layout and the paints run again from the same record.
    p.call("volumePlaneReply", vp, 4, {
      mode: "sagittal", index: 6, horizontal: 0, vertical: 0,
      thickness: 0, blend: 0, slab: false,
    }, { ok: true, residencyId: 8 });
    expect(vp.mprShownStamp).toEqual({ mode: 2, index: 5 });
    expect(laid).toBe(2);
    expect(painted).toBe(4);
  });

  it("prints the probe's flattened value and patient point", () => {
    const p = page(["volumeProbeWords"]);
    expect(p.call("volumeProbeWords", { value: -800, patientX: 10, patientY: 20.5, patientZ: -3.25 }))
      .toBe("-800  (10.00, 20.50, -3.25)");
    expect(p.call("volumeProbeWords", { value: "x" })).toBe("");
  });

  it("maps the pointer's client position onto the plane's pixel grid", () => {
    const p = page(["volumeProbePixel"]);
    const facts = { width: 4, height: 3 };
    const rect = { left: 10, top: 20, width: 8, height: 6 };
    expect(p.call("volumeProbePixel", facts, rect, 10, 20)).toEqual({ column: 0, row: 0 });
    expect(p.call("volumeProbePixel", facts, rect, 14, 23)).toEqual({ column: 2, row: 1 });
    expect(p.call("volumeProbePixel", facts, rect, 18, 26)).toEqual({ column: 3, row: 2 });
    // A point that lands inside a pixel, not on a boundary: the floor
    // names the pixel the pointer is over, S5's P3 row.
    expect(p.call("volumeProbePixel", facts, rect, 13, 23)).toEqual({ column: 1, row: 1 });
    // Outside the canvas clamps to the plane's edge pixels.
    expect(p.call("volumeProbePixel", facts, rect, 0, 0)).toEqual({ column: 0, row: 0 });
    expect(p.call("volumeProbePixel", facts, rect, 99, 99)).toEqual({ column: 3, row: 2 });
    expect(p.call("volumeProbePixel", null, rect, 1, 1)).toBeNull();
  });

  it("admits a held single-frame remote source and refuses a remote cell without one", () => {
    const p = page(["volumeEntryRefusal"]);
    const remote = { remoteDisplayed: true, mprMode: null, seriesKey: "s1" };
    expect(p.call("volumeEntryRefusal", remote)).toBe(
      "MPR requires a single-frame DICOMweb image with a held source.",
    );
    expect(p.call("volumeEntryRefusal", { ...remote, remoteMprSource: {} })).toBeNull();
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
      centre: -823, width: 4, invert: 0, function: 0,
    });
    expect(p.call("volumeWindowMessage", vp, { center: 40, width: 400, fn: "LINEAR_EXACT" })).toEqual({
      centre: 40, width: 400, invert: 0, function: 1,
    });
    expect(p.call("volumeWindowMessage", { invert: true }, { center: 40, width: 400, fn: "SIGMOID" })).toEqual({
      centre: 40, width: 400, invert: 1, function: 2,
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

  it("marks the trap on every MPR cell and respawns only on the next use", () => {
    // S4: the respawn waits for the next user action that needs the
    // worker, never immediate and never in a loop, and every MPR cell,
    // hidden or shown, learns of the trap and shows its named refusal.
    let prepared = 0;
    const p = page(
      ["volumeTrap", "volumeRayControls", "volumeClearRemoteCohorts", "volumeRemoteCohorts", "mprCell", "clearCursor", "cursorPending", "cursorState",
        "volumeCursorQueued", "cursorFlight",
        "CURSOR_OBLIQUE_WORDS", "CURSOR_EDGE_WORDS"],
      {
        volumeWorker: { terminate: () => undefined } as unknown,
        volumeSpawn: 2,
        drag: null,
        viewports: [] as Array<Record<string, unknown>>,
        volumeSentence: () => undefined,
        volumePrepareCell: () => { prepared += 1; },
      },
    );
    // F-252, S3: the trap ends any cursor exchange in flight, dropping the
    // queued worker message and leaving busy to the next exchange.
    (p.context.cursorState as Record<string, unknown>).busy = true;
    p.context.volumeCursorQueued = { message: { kind: "cursor" } };
    p.context.cursorFlight = 5;
    p.context.volumePending = new Map();
    p.context.volumeStagedKeys = new Map([["s1", "resident"]]);
    p.context.volumeStageWaiters = new Map();
    p.context.volumeSeriesIds = new Map();
    const shown = {
      mprMode: "axial", mprResidency: 7, mprDrawnSlab: true, mprDrawnThickness: 10, dom: {
        mprWrap: { hidden: false }, fault: { hidden: true, textContent: "" },
      },
    };
    const hidden = {
      mprMode: "coronal", mprDrawnSlab: true, mprDrawnThickness: 10, dom: {
        mprWrap: { hidden: true }, fault: { hidden: true, textContent: "" },
      },
    };
    const stack = { mprMode: null, dom: { mprWrap: null, fault: { hidden: true, textContent: "" } } };
    const camera = { azimuthDeg: 10, elevationDeg: 5, panXmm: 0, panYmm: 0, zoom: 2 };
    const ray = {
      mprMode: "ray", mprRayFacts: camera, mprRayControls: { ...camera, depth: 0.75 },
      mprShownSnap: { mode: "ray", controls: { ...camera, depth: 0.25 } },
      dom: { mprWrap: { hidden: false }, fault: { hidden: true, textContent: "" } },
    };
    (p.context.viewports as Array<unknown>).push(shown, hidden, stack, ray);
    p.context.promptExportFlight = { id: 8 };
    p.call("volumeTrap");
    expect(p.context.promptExportFlight).toBeNull();
    expect(prepared).toBe(0);
    expect(p.context.volumeWorker).toBeNull();
    expect((p.context.volumeStagedKeys as Map<string, string>).size).toBe(0);
    expect(p.context.volumeCursorQueued).toBeNull();
    expect((p.context.cursorState as Record<string, unknown>).busy).toBe(false);
    expect(p.context.cursorFlight).toBe(6);
    expect(shown.mprMode).toBe("axial");
    expect(shown.mprResidency).toBe(0);
    expect(shown.dom.fault.hidden).toBe(false);
    expect(shown.dom.fault.textContent).toContain("trap");
    expect(shown.dom.mprWrap.hidden).toBe(true);
    expect(hidden.dom.fault.hidden).toBe(false);
    expect(stack.dom.fault.textContent).toBe("");
    expect(ray.mprRayControls).toEqual({ ...camera, depth: 0.25 });
    // N2, slice 5 review pass 1: the trap's reset clears the drawn-slab
    // state the stack return clears, the same two writes the MPR exit
    // makes, on every MPR cell the trap touches.
    expect(shown.mprDrawnSlab).toBe(false);
    expect(shown.mprDrawnThickness).toBe(0);
    expect(hidden.mprDrawnSlab).toBe(false);
    expect(hidden.mprDrawnThickness).toBe(0);
  });

  it("re-asks the readout on every presented event, the unmatched one included, S1", () => {
    // S1's lead ruling after slice D review pass 8: every drawn frame lands
    // a presented event, a GPU draw whose record does not answer reports
    // itself as unmatched, and the page's readout re-ask runs on that event
    // too. The transcription forwards a matched event with the drawn
    // plane's fields and an unmatched one with none, so both re-asks ride
    // the same kind here. The event fields are `volume-worker.test.ts`'s
    // forwarded shapes, and the values are synthetic.
    const probes: Array<[unknown, number, number]> = [];
    const vp = { cell: 3, mprResidency: 9 };
    const p = page(["volumeEvents"], {
      viewports: [null, null, null, vp] as unknown,
      mprCell: () => true,
      valueState: { cell: 3, column: 2, row: 1 },
      volumeRequestProbe: (cell: unknown, column: number, row: number) => {
        probes.push([cell, column, row]);
      },
    });
    p.call("volumeEvents", [
      {
        kind: "presented", viewport: 3, residency: 9, seq: 1,
        mode: 4, index: 16, horizontal: -30, vertical: 15,
      },
    ]);
    p.call("volumeEvents", [
      { kind: "presented", viewport: 3, residency: 9, seq: 2 },
    ]);
    expect(probes).toEqual([[vp, 2, 1], [vp, 2, 1]]);
  });
});

describe("F253 slice 5 page halves", () => {
  it("sends the plane at thickness 0 and the slab above it, Q1's selection rule", () => {
    // The plan's binding sentence: the page sends `plane` at thickness 0
    // and `slab` above 0, a selection rule with no arithmetic. The values
    // are synthetic.
    const p = page(["volumeSlabSelection"]);
    expect(p.call("volumeSlabSelection", 0)).toBe("plane");
    expect(p.call("volumeSlabSelection", -0)).toBe("plane");
    expect(p.call("volumeSlabSelection", -1)).toBe("plane");
    expect(p.call("volumeSlabSelection", Number.NaN)).toBe("plane");
    expect(p.call("volumeSlabSelection", 4.8)).toBe("slab");
    expect(p.call("volumeSlabSelection", 0.05)).toBe("slab");
  });

  it("commits the typed thickness as typed, never clamped to the input's max, N2", () => {
    // Slice 3b review pass 4's N2: a clamped range value is never sent as
    // a new request. The input's max names 3.2, the latest reply's
    // maximum, and the reader commits 6.4 above it: the commit keeps 6.4,
    // because the worker refuses an over-thickness by name and keeps the
    // drawn view, so no clamped value rides a request.
    let scheduled = 0;
    const vp = { mprThicknessMm: 0, mprPlaneDirty: false, dom: { mprThickness: { max: "3.2" } } };
    const p = page(["volumeThicknessCommit"], {
      volumeSchedule: () => { scheduled += 1; },
    });
    p.call("volumeThicknessCommit", vp, "6.4");
    expect(vp.mprThicknessMm).toBe(6.4);
    expect(vp.mprPlaneDirty).toBe(true);
    expect(scheduled).toBe(1);
    // A value the field did not parse leaves the held thickness alone and
    // sends nothing.
    p.call("volumeThicknessCommit", vp, "not-a-number");
    expect(vp.mprThicknessMm).toBe(6.4);
    expect(scheduled).toBe(1);
  });

  it("writes the drawn snapshot on the accepted reply only, never on send, and a mode change leaves it standing", () => {
    // The lead ruling after slice 5 review pass 4: each MPR cell keeps one
    // snapshot of what its canvas shows, the mode, the still index, the
    // two oblique angles, the thickness, the blend and whether a slab is
    // held. It is written only when a reply is presented, a plane or slab
    // drawn, never when a request is sent, and a mode change does not
    // clear it, D3's refused mode switch needing the drawn state to
    // survive its own request. The record is the request's own fields, so
    // a control moved between the send and the reply never rides it. The
    // record also carries the cell's send sequence, counted from 1 per
    // request, and the stack image the cell named at the send, the lead's
    // design after slice 5 review pass 5. Every number here is synthetic.
    const sent: Array<{ message: Record<string, unknown>; done: (reply: unknown) => void }> = [];
    const p = page(
      ["volumeSendPlane", "volumePlaneFields", "volumeModeWire", "volumeWindowFnName",
        "volumeSlabSelection", "volumeNextId", "volumeSetMode", "mprCell",
        "volumeSlabReply", "volumePlaneReply"],
      {
        volumeSend: (message: Record<string, unknown>, transfer: unknown, done: (reply: unknown) => void) => {
          void transfer;
          sent.push({ message, done });
          return true;
        },
        volumeSeriesId: () => 3,
        setTileMode: () => undefined,
        syncStage: () => undefined,
        scheduleLink: () => undefined,
        scheduleHistogram: () => undefined,
        volumePrepareCell: () => undefined,
        volumeSchedule: () => undefined,
        volumeLayout: () => undefined,
        seriesOf: (vp: unknown) => (vp as { __series: unknown }).__series,
        positions: new Map(),
        currentImage: () => null,
        showIndex: () => undefined,
        hideFault: () => undefined,
        volumeSpawn: 1,
        paintEdges: () => undefined,
        paintOverlays: () => undefined,
        volumeStagedPosition: () => null,
        volumeAxisExtent: () => null,
        clearCursor: () => undefined,
        syncVolumeBar: () => undefined,
        volumeRefuseSentence: () => undefined,
      },
    );
    const facts = {
      width: 48, height: 32, columnMm: 1, rowMm: 5, absent: 0,
      letters: ["A", "P", "H", "F"], maxThicknessMm: 50, sampleCount: 3,
    };
    const vp = {
      cell: 0, seriesKey: "s1", mprMode: "axial", mprIndex: 6, viewIndex: 6,
      mprHorizontal: 0, mprVertical: 0, mprGeneration: 1, mprResidency: 7,
      mprSendSeq: 0,
      mprThicknessMm: 10, mprBlend: 0, mprFacts: null as unknown,
      mprWindow: null, mprEntryWindow: null, mprPlaneDirty: true,
      dom: {},
      mprShownStamp: null as { mode: number; index: number } | null,
      mprShownSnap: null as Record<string, unknown> | null,
    };
    // The slab request goes out and the snapshot is still unwritten: the
    // send never writes it, the field reading null before any reply.
    p.call("volumeSendPlane", vp);
    expect(sent).toHaveLength(1);
    const slabSent = sent[0];
    if (!slabSent) throw new Error("the slab request left the page");
    expect(slabSent.message).toMatchObject({
      kind: "slab", mode: 1, index: 6, horizontal: 0, vertical: 0,
      thicknessMm: 10, blend: 0,
    });
    expect(vp.mprShownSnap ?? null).toBeNull();
    // The accepted reply is the draw, and the snapshot lands with the
    // request's own fields beside the reply's facts record.
    slabSent.done({
      ok: true, residencyId: 7, ...facts,
      windowCentre: 150, windowWidth: 400, windowFunction: 0,
    });
    expect(vp.mprShownSnap).toEqual({
      mode: "axial", index: 6, horizontal: 0, vertical: 0,
      seq: 1, viewIndex: 6,
      thickness: 10, blend: 0, slab: true, facts,
    });
    expect(vp.mprShownStamp).toEqual({ mode: 1, index: 6 });
    // The plane draw writes the snapshot the same way at thickness 0, no
    // slab held. The send again writes nothing. A plane facts reply
    // carries no sample count, the slab reply's own field.
    const planeFacts = {
      width: 48, height: 32, columnMm: 1, rowMm: 5, absent: 0,
      letters: ["A", "P", "H", "F"], maxThicknessMm: 50,
    };
    vp.mprThicknessMm = 0;
    vp.mprPlaneDirty = true;
    p.call("volumeSendPlane", vp);
    expect(sent).toHaveLength(2);
    const planeSent = sent[1];
    if (!planeSent) throw new Error("the plane request left the page");
    expect(planeSent.message).toMatchObject({ kind: "plane", mode: 1, index: 6 });
    expect(vp.mprShownSnap).toEqual({
      mode: "axial", index: 6, horizontal: 0, vertical: 0,
      seq: 1, viewIndex: 6,
      thickness: 10, blend: 0, slab: true, facts,
    });
    planeSent.done({
      ok: true, residencyId: 7, ...planeFacts,
      windowCentre: 150, windowWidth: 400, windowFunction: 0,
    });
    expect(vp.mprShownSnap).toEqual({
      mode: "axial", index: 6, horizontal: 0, vertical: 0,
      seq: 2, viewIndex: 6,
      thickness: 0, blend: 0, slab: false, facts: planeFacts,
    });
    // A mode change clears the shown stamp and the facts, the plane dirty
    // for the new mode's request, and never the snapshot, D3's refused
    // mode switch needing the drawn state to survive.
    const kept = vp.mprShownSnap;
    void p.call("volumeSetMode", vp, "sagittal");
    expect(vp.mprMode).toBe("sagittal");
    expect(vp.mprShownStamp).toBeNull();
    expect(vp.mprFacts).toBeNull();
    expect(vp.mprShownSnap).toBe(kept);
  });

  it("restores the cell and every control from the drawn snapshot, the lead ruling after slice 5 review pass 4", () => {
    // The one restore the ruling names: every refusal of a plane or a
    // slab, from any control, puts the cell's state and every control back
    // on the drawn snapshot, the record of what the canvas shows, never
    // from the refused request or a refusal record. The mode, the still
    // index, the two angles, the thickness and the blend go back, the
    // shown stamp is rewritten for the cursor's commit rule, and the
    // facts record comes back so the letters, the corners, the readout
    // and the maximum are repainted from the drawn plane. A cell with no
    // snapshot holds no drawn plane, so nothing stands to restore. Every
    // number here is synthetic.
    let synced = 0;
    let laid = 0;
    let painted = 0;
    const p = page(["volumeRefusalRestore", "volumeModeWire"], {
      volumeLayout: () => { laid += 1; },
      paintEdges: () => { painted += 1; },
      paintOverlays: () => { painted += 1; },
      syncVolumeBar: () => { synced += 1; },
    });
    const facts = { width: 48, height: 32, letters: ["A", "P", "H", "F"], maxThicknessMm: 50 };
    // A refused mode switch, review pass 4's case C: the cell reads
    // sagittal at 24 with the refused angles and thickness, while the
    // canvas still shows the axial 6 slab the snapshot names.
    const vp = {
      mprShownSnap: {
        mode: "axial", index: 6, horizontal: 0, vertical: 0,
        thickness: 10, blend: 0, slab: true, facts,
      },
      mprMode: "sagittal", mprIndex: 24, viewIndex: 24,
      mprHorizontal: 15, mprVertical: -10,
      mprThicknessMm: 0, mprBlend: 2, mprFacts: null, mprPendingStart: true,
      mprShownStamp: null as { mode: number; index: number } | null,
    };
    p.call("volumeRefusalRestore", vp);
    expect(vp.mprMode).toBe("axial");
    expect(vp.mprIndex).toBe(6);
    expect(vp.viewIndex).toBe(6);
    expect(vp.mprHorizontal).toBe(0);
    expect(vp.mprVertical).toBe(0);
    expect(vp.mprThicknessMm).toBe(10);
    expect(vp.mprBlend).toBe(0);
    expect(vp.mprFacts).toBe(facts);
    expect(vp.mprPendingStart).toBe(false);
    expect(vp.mprShownStamp).toEqual({ mode: 1, index: 6 });
    expect(laid).toBe(1);
    expect(painted).toBe(2);
    expect(synced).toBe(1);
    // D2 of slice 5 review pass 5: an acquired snapshot restores the stack
    // image the acquired plane showed. In acquired mode the still index is
    // a staged stack position and viewIndex is the stack image the scroll
    // wrote, so a refused switch away from acquired returns viewIndex to
    // the image the drawn acquired plane named at its send, never the
    // refused axis centre.
    const acquired = {
      mprShownSnap: {
        mode: "acquired", index: 4, viewIndex: 2, horizontal: 0, vertical: 0,
        thickness: 0, blend: 0, slab: false, facts,
      },
      mprMode: "sagittal", mprIndex: 24, viewIndex: 24,
      mprHorizontal: 0, mprVertical: 0,
      mprThicknessMm: 0, mprBlend: 0, mprFacts: null, mprPendingStart: true,
      mprShownStamp: null as { mode: number; index: number } | null,
    };
    p.call("volumeRefusalRestore", acquired);
    expect(acquired.mprMode).toBe("acquired");
    expect(acquired.mprIndex).toBe(4);
    expect(acquired.viewIndex).toBe(2);
    expect(acquired.mprShownStamp).toEqual({ mode: 0, index: 4 });
    expect(synced).toBe(2);
    // A refused acquired scroll from image 2 to image 3: the scroll wrote
    // viewIndex 3 and the staged position 5, and the restore returns both
    // to the drawn image, so the next step goes to image 3 again.
    const scrolled = {
      mprShownSnap: {
        mode: "acquired", index: 4, viewIndex: 2, horizontal: 0, vertical: 0,
        thickness: 0, blend: 0, slab: false, facts,
      },
      mprMode: "acquired", mprIndex: 5, viewIndex: 3, rotation: 15,
      mprHorizontal: 0, mprVertical: 0,
      mprThicknessMm: 0, mprBlend: 0, mprFacts: null, mprPendingStart: false,
      mprShownStamp: null as { mode: number; index: number } | null,
    };
    p.call("volumeRefusalRestore", scrolled);
    expect(scrolled.mprIndex).toBe(4);
    expect(scrolled.viewIndex).toBe(2);
    // A snapshot carrying no finite turn puts no turn back.
    expect(scrolled.rotation).toBe(15);
    expect(synced).toBe(3);
    // D1 of slice 5 review pass 6: the snapshot records the turn the
    // shown picture is displayed at, and every refusal puts it back
    // whatever the modes. A refused mode switch returns the axial plane
    // to its 90, and a refused scroll inside the drawn mode returns the
    // 30 the reader's own turn wrote into the snapshot.
    const turned = {
      mprShownSnap: {
        mode: "axial", index: 6, viewIndex: 6, horizontal: 0, vertical: 0,
        thickness: 0, blend: 0, slab: false, facts, rotation: 90,
      },
      mprMode: "sagittal", mprIndex: 24, viewIndex: 24, rotation: 0,
      mprHorizontal: 0, mprVertical: 0,
      mprThicknessMm: 0, mprBlend: 0, mprFacts: null, mprPendingStart: true,
      mprShownStamp: null as { mode: number; index: number } | null,
    };
    p.call("volumeRefusalRestore", turned);
    expect(turned.mprMode).toBe("axial");
    expect(turned.rotation).toBe(90);
    const sameMode = {
      mprShownSnap: {
        mode: "axial", index: 6, viewIndex: 6, horizontal: 0, vertical: 0,
        thickness: 0, blend: 0, slab: false, facts, rotation: 30,
      },
      mprMode: "axial", mprIndex: 7, viewIndex: 7, rotation: 40,
      mprHorizontal: 0, mprVertical: 0,
      mprThicknessMm: 0, mprBlend: 0, mprFacts: null, mprPendingStart: false,
      mprShownStamp: null as { mode: number; index: number } | null,
    };
    p.call("volumeRefusalRestore", sameMode);
    expect(sameMode.mprIndex).toBe(6);
    expect(sameMode.rotation).toBe(30);
    expect(synced).toBe(5);
    // A cell with no snapshot holds no drawn plane, the tier C entry
    // before its first draw: the refusal leaves the state alone.
    const bare = { mprShownSnap: null, mprIndex: 7, mprThicknessMm: 60 };
    p.call("volumeRefusalRestore", bare);
    expect(bare.mprIndex).toBe(7);
    expect(bare.mprThicknessMm).toBe(60);
    expect(synced).toBe(5);
  });

  it("restores on a refusal of the cell's newest request only, D1 and D3 of slice 5 review pass 5", () => {
    // The lead's design after slice 5 review pass 5, D1: each MPR cell
    // carries a send sequence, and a refused reply restores from the drawn
    // snapshot only when its request is the cell's newest. A refusal of an
    // older request while a newer one is in flight leaves the state as the
    // newer request set it, and the newer reply writes the truth when it
    // lands. D3: a mode switch records the drawn plane's planar turn before
    // it resets the turn, only while the cell still shows the drawn mode,
    // so a second switch before the reply keeps the first record. Every
    // number here is synthetic.
    const sent: Array<{ message: Record<string, unknown>; done: (reply: unknown) => void }> = [];
    const p = page(
      ["volumeSendPlane", "volumePlaneFields", "volumeModeWire", "volumeWindowFnName",
        "volumeSlabSelection", "volumeNextId", "volumeSetMode", "mprCell",
        "volumeSlabReply", "volumePlaneReply", "volumeRefusalRestore", "volumeReaderTurn"],
      {
        volumeSend: (message: Record<string, unknown>, transfer: unknown, done: (reply: unknown) => void) => {
          void transfer;
          sent.push({ message, done });
          return true;
        },
        volumeSeriesId: () => 3,
        setTileMode: () => undefined,
        syncStage: () => undefined,
        scheduleLink: () => undefined,
        scheduleHistogram: () => undefined,
        volumePrepareCell: () => undefined,
        volumeSchedule: () => undefined,
        volumeLayout: () => undefined,
        seriesOf: () => null,
        positions: new Map(),
        currentImage: () => null,
        showIndex: () => undefined,
        hideFault: () => undefined,
        volumeSpawn: 1,
        paintEdges: () => undefined,
        paintOverlays: () => undefined,
        volumeStagedPosition: () => null,
        volumeAxisExtent: () => null,
        clearCursor: () => undefined,
        syncVolumeBar: () => undefined,
        volumeRefuseSentence: () => undefined,
      },
    );
    const facts = {
      width: 48, height: 32, columnMm: 1, rowMm: 5, absent: 0,
      letters: ["A", "P", "H", "F"], maxThicknessMm: 50, sampleCount: 3,
    };
    const accepted = { ok: true, residencyId: 7, ...facts, windowCentre: 150, windowWidth: 400, windowFunction: 0 };
    const refused = { ok: false, name: "slab-incomplete", residencyId: 7 };
    const vp = {
      cell: 0, seriesKey: "s1", mprMode: "axial", mprIndex: 6, viewIndex: 6,
      mprHorizontal: 0, mprVertical: 0, mprGeneration: 1, mprResidency: 7,
      mprSendSeq: 0, rotation: 0,
      mprThicknessMm: 10, mprBlend: 0, mprFacts: null as unknown,
      mprWindow: null, mprEntryWindow: null, mprPlaneDirty: true,
      mprPendingStart: false,
      dom: {},
      mprShownStamp: null as { mode: number; index: number } | null,
      mprShownSnap: null as Record<string, unknown> | null,
    };
    const take = (at: number) => {
      const entry = sent[at];
      if (!entry) throw new Error("request " + at + " left the page");
      return entry;
    };
    // The held 10 mm slab is drawn.
    p.call("volumeSendPlane", vp);
    take(0).done(accepted);
    expect(vp.mprShownSnap).toMatchObject({ thickness: 10, slab: true });
    // 60 then 20 go out before either reply, the review's two flushes.
    vp.mprThicknessMm = 60;
    p.call("volumeSendPlane", vp);
    vp.mprThicknessMm = 20;
    p.call("volumeSendPlane", vp);
    expect(take(1).message).toMatchObject({ kind: "slab", thicknessMm: 60 });
    expect(take(2).message).toMatchObject({ kind: "slab", thicknessMm: 20 });
    // The older 60 is refused while the 20 is in flight: no restore, the
    // cell stays on the 20 the newer request set.
    take(1).done(refused);
    expect(vp.mprThicknessMm).toBe(20);
    // The 20 is drawn and its snapshot lands.
    take(2).done(accepted);
    expect(vp.mprShownSnap).toMatchObject({ thickness: 20, slab: true });
    expect(vp.mprThicknessMm).toBe(20);
    // A refusal of the newest request restores from the snapshot.
    vp.mprThicknessMm = 60;
    p.call("volumeSendPlane", vp);
    take(3).done(refused);
    expect(vp.mprThicknessMm).toBe(20);
    // The plane branch carries the same sequence: two scrolls at
    // thickness 0, the older refused while the newer is in flight leaves
    // the newer index, and the newer refused restores the drawn one.
    vp.mprThicknessMm = 0;
    p.call("volumeSendPlane", vp);
    take(4).done({ ...accepted, sampleCount: undefined });
    expect(vp.mprShownSnap).toMatchObject({ index: 6, thickness: 0, slab: false });
    vp.mprIndex = 7;
    p.call("volumeSendPlane", vp);
    vp.mprIndex = 8;
    p.call("volumeSendPlane", vp);
    expect(take(5).message).toMatchObject({ kind: "plane", index: 7 });
    expect(take(6).message).toMatchObject({ kind: "plane", index: 8 });
    take(5).done({ ok: false, name: "plane-out-of-range", residencyId: 7 });
    expect(vp.mprIndex).toBe(8);
    take(6).done({ ok: false, name: "plane-out-of-range", residencyId: 7 });
    expect(vp.mprIndex).toBe(6);
    // D3, with the turn in the snapshot after slice 5 review pass 6: a
    // reader turns the drawn axial plane to 90, then two mode switches
    // go out before any reply. Each switch resets the turn and neither
    // touches the snapshot, so the refusal of the newest request puts the
    // turn back.
    vp.rotation = 90;
    p.call("volumeReaderTurn", vp);
    void p.call("volumeSetMode", vp, "sagittal");
    expect(vp.rotation).toBe(0);
    void p.call("volumeSetMode", vp, "coronal");
    vp.mprPlaneDirty = true;
    p.call("volumeSendPlane", vp);
    take(7).done({ ok: false, name: "plane-out-of-range", residencyId: 7 });
    expect(vp.mprMode).toBe("axial");
    expect(vp.rotation).toBe(90);
  });

  it("keeps the shown picture's turn in the drawn snapshot, D1 of slice 5 review pass 6", () => {
    // The lead ruling after slice 5 review pass 6: the drawn snapshot
    // records the turn the shown picture is displayed at. An accepted
    // reply writes the reader's turn at that moment, the reader's own
    // rotation of the shown picture updates it, a mode switch pending or
    // not, a mode switch's reset to 0 does not, and every
    // refusal of the newest request puts it back whatever the modes. The
    // two sequences are the review's, and every number is synthetic.
    const sent: Array<{ message: Record<string, unknown>; done: (reply: unknown) => void }> = [];
    const p = page(
      ["volumeSendPlane", "volumePlaneFields", "volumeModeWire", "volumeWindowFnName",
        "volumeSlabSelection", "volumeNextId", "volumeSetMode", "mprCell",
        "volumeSlabReply", "volumePlaneReply", "volumeRefusalRestore", "volumeReaderTurn"],
      {
        volumeSend: (message: Record<string, unknown>, transfer: unknown, done: (reply: unknown) => void) => {
          void transfer;
          sent.push({ message, done });
          return true;
        },
        volumeSeriesId: () => 3,
        setTileMode: () => undefined,
        syncStage: () => undefined,
        scheduleLink: () => undefined,
        scheduleHistogram: () => undefined,
        volumePrepareCell: () => undefined,
        volumeSchedule: () => undefined,
        volumeLayout: () => undefined,
        seriesOf: () => null,
        positions: new Map(),
        currentImage: () => null,
        showIndex: () => undefined,
        hideFault: () => undefined,
        volumeSpawn: 1,
        paintEdges: () => undefined,
        paintOverlays: () => undefined,
        volumeStagedPosition: () => null,
        volumeAxisExtent: (mode: string) => ({ axial: 12, sagittal: 48, coronal: 32 } as Record<string, number>)[mode] ?? null,
        clearCursor: () => undefined,
        syncVolumeBar: () => undefined,
        volumeRefuseSentence: () => undefined,
      },
    );
    const accepted = {
      ok: true, residencyId: 7, width: 48, height: 32, columnMm: 1, rowMm: 5, absent: 0,
      letters: ["A", "P", "H", "F"], maxThicknessMm: 50,
      windowCentre: 150, windowWidth: 400, windowFunction: 0,
    };
    const refused = { ok: false, name: "plane-out-of-range", residencyId: 7 };
    const vp = {
      cell: 0, seriesKey: "s1", mprMode: "axial", mprIndex: 6, viewIndex: 6,
      mprHorizontal: 0, mprVertical: 0, mprGeneration: 1, mprResidency: 7,
      mprSendSeq: 0, rotation: 0,
      mprThicknessMm: 0, mprBlend: 0, mprFacts: null as unknown,
      mprWindow: null, mprEntryWindow: null, mprPlaneDirty: true,
      mprPendingStart: false,
      dom: {},
      mprShownStamp: null as { mode: number; index: number } | null,
      mprShownSnap: null as Record<string, unknown> | null,
    };
    const take = (at: number) => {
      const entry = sent[at];
      if (!entry) throw new Error("request " + at + " left the page");
      return entry;
    };
    const switchTo = (mode: string) => {
      void p.call("volumeSetMode", vp, mode);
      vp.mprPlaneDirty = true;
    };
    // The axial plane is drawn unturned, so its snapshot records 0.
    p.call("volumeSendPlane", vp);
    take(0).done(accepted);
    expect(vp.mprShownSnap).toMatchObject({ mode: "axial", rotation: 0 });
    // The reader turns the shown axial plane to 90, and the snapshot
    // follows the turn.
    vp.rotation = 90;
    p.call("volumeReaderTurn", vp);
    expect(vp.mprShownSnap).toMatchObject({ mode: "axial", rotation: 90 });

    // The first sequence: sagittal and back to axial in one frame. The
    // switch resets the turn and leaves the snapshot's 90, and the one
    // axial request goes out and is refused as the newest.
    switchTo("sagittal");
    expect(vp.rotation).toBe(0);
    expect(vp.mprShownSnap).toMatchObject({ mode: "axial", rotation: 90 });
    switchTo("axial");
    expect(vp.rotation).toBe(0);
    p.call("volumeSendPlane", vp);
    expect(take(1).message).toMatchObject({ kind: "plane", mode: 1, index: 6 });
    take(1).done(refused);
    expect(vp.mprMode).toBe("axial");
    expect(vp.rotation).toBe(90);

    // The second sequence: sagittal then coronal, each sent before either
    // reply. Sagittal is drawn while the cell shows the coronal reset's
    // 0, so the sagittal snapshot records 0, and the coronal refusal puts
    // the cell on sagittal at its own 0, never the axial 90.
    switchTo("sagittal");
    p.call("volumeSendPlane", vp);
    switchTo("coronal");
    p.call("volumeSendPlane", vp);
    expect(take(2).message).toMatchObject({ kind: "plane", mode: 2, index: 24 });
    expect(take(3).message).toMatchObject({ kind: "plane", mode: 3, index: 16 });
    take(2).done(accepted);
    expect(vp.mprShownSnap).toMatchObject({ mode: "sagittal", rotation: 0 });
    take(3).done(refused);
    expect(vp.mprMode).toBe("sagittal");
    expect(vp.rotation).toBe(0);

    // A reader turn of the shown sagittal plane to 30 reaches the
    // snapshot, so a refused scroll inside the mode keeps it.
    vp.rotation = 30;
    p.call("volumeReaderTurn", vp);
    vp.mprIndex = 25;
    p.call("volumeSendPlane", vp);
    take(4).done(refused);
    expect(vp.mprIndex).toBe(24);
    expect(vp.rotation).toBe(30);
    // An accepted scroll writes the turn the reader shows at the reply.
    vp.mprIndex = 25;
    p.call("volumeSendPlane", vp);
    vp.rotation = 40;
    take(5).done(accepted);
    expect(vp.mprShownSnap).toMatchObject({ mode: "sagittal", index: 25, rotation: 40 });
    // A turn while a switch is pending turns the picture the canvas still
    // shows, the drawn sagittal plane, so the snapshot follows it, the
    // lead's correction after slice 5 review pass 6, and the refused
    // switch shows the sagittal plane at the reader's latest turn.
    switchTo("coronal");
    expect(vp.mprShownSnap).toMatchObject({ mode: "sagittal", rotation: 40 });
    vp.rotation = 10;
    p.call("volumeReaderTurn", vp);
    expect(vp.mprShownSnap).toMatchObject({ mode: "sagittal", rotation: 10 });
    p.call("volumeSendPlane", vp);
    take(6).done(refused);
    expect(vp.mprMode).toBe("sagittal");
    expect(vp.rotation).toBe(10);
  });

  it("re-reads every other MPR cell's maximum when a cell's held slab changes, pass 6 of slice 3b", () => {
    // Pass 6's ruling: the shown maximum is computed on read, never
    // stored, so the page re-reads a cell's maximum whenever any cell's
    // held slab changes. A presented event naming a slab draw on cell 0
    // marks the other MPR cell's re-read and adopts the drawn thickness
    // the payload carries, and a plane draw after a slab marks it again,
    // the held slab having gone. The stack cell and the drawing cell
    // itself are not marked, the drawing cell's own reply record already
    // being fresh.
    let scheduled = 0;
    const slabCell = { cell: 0, mprResidency: 9, mprDrawnSlab: false, mprDrawnThickness: 0 };
    const otherCell = { cell: 1, mprResidency: 9, mprMaxDirty: false };
    const stackCell = { cell: 2, mprResidency: 0, mprMaxDirty: false };
    const p = page(["volumeEvents"], {
      viewports: [slabCell, otherCell, stackCell] as unknown,
      mprCell: (vp: { cell: number }) => vp.cell !== 2,
      volumeSchedule: () => { scheduled += 1; },
      syncVolumeBar: () => undefined,
      valueState: { cell: -1, column: -1, row: -1 },
      volumeRequestProbe: () => undefined,
    });
    // A plane draw on cell 0: no held slab before or after, no re-read.
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 9, slabThickness: 0 }]);
    expect(otherCell.mprMaxDirty).toBe(false);
    expect(scheduled).toBe(0);
    // The first slab draw: the other MPR cell's maximum is re-read.
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 9, slabThickness: 10 }]);
    expect(otherCell.mprMaxDirty).toBe(true);
    expect(stackCell.mprMaxDirty).toBe(false);
    expect(scheduled).toBe(1);
    expect(slabCell.mprDrawnSlab).toBe(true);
    expect(slabCell.mprDrawnThickness).toBe(10);
    // N3, slice 5 review pass 1: a presented frame at the held thickness,
    // a window drag's re-present on a slab cell, marks nothing and
    // schedules nothing, the shared budget the admission charges being
    // unchanged by the drag.
    otherCell.mprMaxDirty = false;
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 9, slabThickness: 10 }]);
    expect(otherCell.mprMaxDirty).toBe(false);
    expect(scheduled).toBe(1);
    // Another slab draw at a new thickness: the held bytes changed, so
    // the re-read marks again.
    otherCell.mprMaxDirty = false;
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 9, slabThickness: 5 }]);
    expect(otherCell.mprMaxDirty).toBe(true);
    expect(scheduled).toBe(2);
    // The plane draw after a slab: the held slab went, the re-read marks.
    otherCell.mprMaxDirty = false;
    slabCell.mprDrawnSlab = true;
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 9, slabThickness: 0 }]);
    expect(otherCell.mprMaxDirty).toBe(true);
    expect(scheduled).toBe(3);
    expect(slabCell.mprDrawnSlab).toBe(false);
    expect(slabCell.mprDrawnThickness).toBe(0);
  });

  it("refreshes remote segmentation actions only after the drawn slab flag changes", () => {
    const vp = { cell: 0, mprResidency: 9, mprDrawnSlab: false, mprDrawnThickness: 0 };
    const syncRemoteSegmentationActions = vi.fn(() => vp.mprDrawnSlab);
    const p = page(["volumeEvents"], {
      activeCell: 0, viewports: [vp], remoteConfig: {}, mprCell: () => true,
      syncRemoteSegmentationActions, volumeSchedule: () => undefined,
      syncVolumeBar: () => undefined, valueState: { cell: -1, column: -1, row: -1 },
    });
    const presented = { kind: "presented", viewport: 0, residency: 9 };
    p.call("volumeEvents", [
      { ...presented, slabThickness: 4 },
      { ...presented, slabThickness: 6 },
      { ...presented, slabThickness: 0 },
    ]);
    expect(syncRemoteSegmentationActions.mock.results.map(result => result.value)).toEqual([true, false]);
  });

  it("re-reads the other cells when the held slab's charge changes at an equal thickness, D2 of slice 5 review pass 2", () => {
    // D2's ruling: the shared admission charge is the held slab's stamp
    // width times height times sample count, which moves with the series,
    // the mode, the oblique angles and the thickness, so the re-read's
    // gate compares that identity, never the thickness alone. An axial to
    // sagittal switch at the equal 10 mm re-presents the same thickness
    // and charges 48 x 32 x 3 against 32 x 12 x 11, so the mark runs
    // with the thickness unmoved, an oblique angle move and a series
    // replace mark with it, and the same identity presenting again, a
    // window drag's re-present, or a scroll, whose index is not the
    // charge, marks nothing.
    let scheduled = 0;
    const slabCell = { cell: 0, mprResidency: 9, mprDrawnSlab: false, mprDrawnThickness: 0 };
    const otherCell = { cell: 1, mprResidency: 9, mprMaxDirty: false };
    const p = page(["volumeEvents"], {
      viewports: [slabCell, otherCell] as unknown,
      mprCell: (vp: { cell: number }) => vp.cell !== 2,
      volumeSchedule: () => { scheduled += 1; },
      syncVolumeBar: () => undefined,
      valueState: { cell: -1, column: -1, row: -1 },
      volumeRequestProbe: () => undefined,
    });
    // The axial slab at 10 mm arrives: the identity the later events vary.
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 9,
      slabThickness: 10, mode: 1, index: 6, horizontal: 0, vertical: 0 }]);
    expect(otherCell.mprMaxDirty).toBe(true);
    expect(scheduled).toBe(1);
    // The sagittal switch at the equal 10 mm: the mode moved inside MPR,
    // the charge moved with it, the mark runs.
    otherCell.mprMaxDirty = false;
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 9,
      slabThickness: 10, mode: 2, index: 24, horizontal: 0, vertical: 0 }]);
    expect(otherCell.mprMaxDirty).toBe(true);
    expect(scheduled).toBe(2);
    // An oblique angle move at the equal thickness marks too.
    otherCell.mprMaxDirty = false;
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 9,
      slabThickness: 10, mode: 2, index: 24, horizontal: 15, vertical: 0 }]);
    expect(otherCell.mprMaxDirty).toBe(true);
    expect(scheduled).toBe(3);
    // The other angle moves alone at the equal thickness and marks too,
    // N1 of slice 5 review pass 3: the charge moves with the vertical
    // angle the same way it moves with the horizontal one, so an event
    // that moves only the vertical angle is a new identity, red with
    // event.vertical dropped from the stamp.
    otherCell.mprMaxDirty = false;
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 9,
      slabThickness: 10, mode: 2, index: 24, horizontal: 15, vertical: -10 }]);
    expect(otherCell.mprMaxDirty).toBe(true);
    expect(scheduled).toBe(4);
    // A series replace at the equal thickness and mode: the new
    // residency's slab charges the replaced series' own bytes.
    otherCell.mprMaxDirty = false;
    slabCell.mprResidency = 12;
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 12,
      slabThickness: 10, mode: 2, index: 24, horizontal: 15, vertical: -10 }]);
    expect(otherCell.mprMaxDirty).toBe(true);
    expect(scheduled).toBe(5);
    // The same identity presenting again: a window drag's re-present, no
    // mark, N3's quiet rule under the wider gate.
    otherCell.mprMaxDirty = false;
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 12,
      slabThickness: 10, mode: 2, index: 24, horizontal: 15, vertical: -10 }]);
    expect(otherCell.mprMaxDirty).toBe(false);
    expect(scheduled).toBe(5);
    // A scroll at the held slab: the index is not the charge, no mark.
    otherCell.mprMaxDirty = false;
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 12,
      slabThickness: 10, mode: 2, index: 25, horizontal: 15, vertical: -10 }]);
    expect(otherCell.mprMaxDirty).toBe(false);
    expect(scheduled).toBe(5);
    // An event that names no plane at the held thickness: the tick's
    // present before any plane drew, or a draw whose record does not
    // answer. It carries no identity to compare, so the thickness-only
    // rule marks nothing and the stored identity stands for the next
    // named event, the same identity presenting again marking nothing.
    otherCell.mprMaxDirty = false;
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 12, slabThickness: 10 }]);
    expect(otherCell.mprMaxDirty).toBe(false);
    expect(scheduled).toBe(5);
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 12,
      slabThickness: 10, mode: 2, index: 24, horizontal: 15, vertical: -10 }]);
    expect(otherCell.mprMaxDirty).toBe(false);
    expect(scheduled).toBe(5);
    // The same unnamed event at thickness 0: the held slab went, the
    // thickness rule marks.
    otherCell.mprMaxDirty = false;
    p.call("volumeEvents", [{ kind: "presented", viewport: 0, residency: 12, slabThickness: 0 }]);
    expect(otherCell.mprMaxDirty).toBe(true);
    expect(scheduled).toBe(6);
  });
});

describe("F254 settled fusion sources", () => {
  function setup(files: Array<{ arrayBuffer: () => Promise<ArrayBuffer> }> = [], remoteGlobals: Record<string, unknown> = {}) {
    const makeView = (cell: number, seriesKey: string, residency: number) => ({
      cell, seriesKey, mprSeriesKey: seriesKey, mprSpawn: 2, mprGeneration: 3 + cell,
      mprResidency: residency, mprMode: "axial", mprShownStamp: { mode: 1, index: 4 },
      mprShownSnap: { seq: 6 }, mprSendSeq: 6, mprFacts: { width: 32, height: 16 },
      mprWindow: { center: cell ? 35 : 2, width: 2, fn: "LINEAR" },
      mprSentWidth: 300, mprSentHeight: 220, mprSentDpr: 1,
      mprFusion: null as null | { applied: Record<string, Record<string, number>> | null; presentation: unknown },
      mprPlaneDirty: false, dom: { fusionBar: {} },
    });
    const base = makeView(0, "base", 11);
    const overlay = makeView(1, "overlay", 13);
    const messages: Array<{ message: Record<string, unknown>; transfer: unknown; done: ((reply: unknown) => void) | null }> = [];
    const schedule = vi.fn();
    const layout = vi.fn();
    const ordinaryPlane = vi.fn();
    const refuse = vi.fn();
    const syncFusion = vi.fn();
    const paintValue = vi.fn();
    const valueState = { generation: 0, cell: -1, column: -1, row: -1, shown: "", shownColumn: -1, shownRow: -1 };
    const resetValue = () => { valueState.generation += 1; valueState.shown = ""; };
    const worker = {};
    const folder = { key: "folder", images: files.map((file) => ({ file })) };
    let nextDetached = 27;
    const fileWindow = vi.fn(() => ({ center: 35, width: 2, fn: "LINEAR" }));
    const p = page([
      "volumeFusionSource", "volumeFusionRemoteCohort", "volumeFusionSourceCurrent", "volumeFusionCurrent",
      "volumeFusionForgetFile", "volumeFusionPair", "volumeFusionMatches",
      "volumeFusionRelease", "volumeFusionLeave", "volumeFusionSourceLeaving", "volumeFusionEnter", "volumeFusionPrepare",
      "volumeFusionStageLocal", "volumeFusionCancelLocal", "volumeFusionKeepLocal", "volumeFusionLocalPost", "volumeStagePlan",
      "volumeFusionSelectRemote", "volumeFusionStageRemote", "volumeFusionCancelRemote",
      "volumeRetrieveRemoteCohort", "volumeStageRemoteSlice", "volumeRemoteRefusal",
      "volumeFusionControl", "volumeFusionSetting", "volumeFusionAppearanceEquals", "volumeFusionRestoreAppearance",
      "FUSION_APPEARANCE_FIELDS", "volumeFusionPresentation", "volumeFusionFlush", "volumeFlush", "mprCell", "volumeWindowMessage", "volumeWindowFnWire",
      "volumeFusionSameExtent",
      "volumeFusionQueueProbe", "volumeFusionProbeSelected", "volumeFusionSendProbe",
    ], {
      volumeWorker: worker, volumeSpawn: 2, volumeNextId: 1,
      volumeSeriesIds: new Map([["base", 5], ["overlay", 7]]),
      volumeSeriesId: () => nextDetached++, seriesByKey: new Map([["folder", folder]]),
      PLAIN_VIEW: {}, changedFiles: new Set(),
      fileWindowNumbers: fileWindow,
      viewports: [base, overlay], shownViewports: () => [base, overlay], cellShown: () => true,
      volumeSend: (message: Record<string, unknown>, transfer: unknown, done: ((reply: unknown) => void) | null) => {
        messages.push({ message, transfer, done });
        return true;
      },
      volumeSchedule: schedule, volumeLayout: layout, volumeRefuseSentence: refuse,
      volumeCursorQueued: null, volumeSendPlane: ordinaryPlane, cursorState: { ticket: 0 }, leavePointerFor: vi.fn(),
      paintValue, valueState, resetValue,
      volumeSentence: vi.fn(), syncVolumeBar: vi.fn(), volumeFusionSync: syncFusion, clearCursor: vi.fn(), ...remoteGlobals,
    });
    const pair = { back: { series: 5, residencyId: 11 }, front: { series: 7, residencyId: 13 } };
    const serial = 0xfedc_ba98_7654_3210n;
    const prepared = { kind: "fusionPrepared", id: 1, viewport: 0, generation: 3, ok: true, serial, ...pair };
    const drawn = { ...prepared, kind: "fusionFacts", id: 2, mode: 1, index: 4, width: 2, height: 2,
      rect: [0, 35, 300, 150], ready: true, absentBack: 0, absentFront: 0 };
    return { p, base, overlay, messages, layout, refuse, syncFusion, prepared, drawn, serial, pair, ordinaryPlane, fileWindow,
      paintValue, valueState };
  }

  function displayedRemote(base: ReturnType<typeof setup>["base"]) {
    const source = { identity: { studyUid: "2.25.254.1", seriesUid: "2.25.254.2", instanceUid: "2.25.254.3" } };
    const cohort = { source, controller: new AbortController(), cells: new Map([[base, base.mprGeneration]]), ready: true, series: 51 };
    const remote = { source, cohort, shown: true, invert: true };
    Object.assign(base, { remoteDisplayed: true, mprRemote: remote });
    return remote;
  }

  it("requires a planar fusion base even while a ray still holds its earlier plane stamp", () => {
    const sentence = vi.fn();
    const { p, base, overlay, messages } = setup([], { volumeSentence: sentence });
    base.mprMode = "ray";
    p.call("volumeFusionEnter", base, overlay);
    expect(base.mprFusion).toBeNull();
    expect(messages).toEqual([]);
    expect(sentence).toHaveBeenCalledWith("Choose an acquired or named MPR plane as the fusion base.");

    base.mprMode = "axial";
    p.call("volumeFusionEnter", base, overlay);
    expect(messages[0]?.message).toMatchObject({ kind: "fusion-prepare", viewport: base.cell });
  });

  it.each(["accepted", "refused", "retired"])("keeps fusion until the current 3D trial is %s", (outcome) => {
    const oldFacts = { width: 32, height: 16 };
    const fusion = { applied: { back: {}, front: {} }, front: {}, serial: 13n };
    const base = {
      cell: 0, dom: { fusionBar: {} }, mprMode: "axial", mprGeneration: 3,
      mprResidency: 11, mprSendSeq: 5, mprFacts: oldFacts, mprFusion: fusion,
      mprShownSnap: { mode: "axial", index: 4, horizontal: 0, vertical: 0,
        thickness: 0, blend: 0, facts: oldFacts, rotation: 0 },
    };
    const release = vi.fn();
    const refuse = vi.fn();
    const noChange = () => undefined;
    const p = page(["volumeSetMode", "volumeRayReply", "volumeRefusalRestore"], {
      viewports: [base], activeCell: 0, drag: null, mprCell: () => true,
      volumeRayFit: () => ({ zoom: 1 }), volumeAxisExtent: () => 1,
      volumeModeWire: () => 1, volumeFusionRelease: release, volumeRefuseSentence: refuse,
      clearCursor: noChange, volumeLayout: noChange, syncStage: noChange,
      paintEdges: noChange, paintOverlays: noChange, scheduleLink: noChange,
      scheduleHistogram: noChange, volumeSchedule: noChange, syncVolumeBar: noChange,
    });
    p.call("volumeSetMode", base, "ray");
    expect(base.mprMode).toBe("ray");
    expect(base.mprFusion).toBe(fusion);
    expect(release).not.toHaveBeenCalled();
    Object.assign(base, { mprPlaneDirty: false });

    const failed = { ok: false, kind: "rayFacts", name: "ray-budget" };
    const drawn = { ok: true, kind: "rayFacts", residencyId: 11, residentBricks: 1, totalBricks: 1 };

    p.call("volumeRayReply", base, 2, base.mprSendSeq, drawn);
    expect(base.mprFusion).toBe(fusion);
    expect(release).not.toHaveBeenCalled();
    if (outcome === "retired") {
      const trial = base.mprSendSeq;
      p.call("volumeFusionLeave", base, true);
      expect(base).toMatchObject({ mprMode: "axial", mprFusion: null, mprPlaneDirty: true });
      expect(base.mprFacts).toBe(oldFacts);
      expect(release).toHaveBeenCalledExactlyOnceWith(base, fusion, 13n);
      p.call("volumeRayReply", base, 3, trial, drawn);
      expect(base).toMatchObject({ mprMode: "axial", mprFusion: null, mprPlaneDirty: true });
      return;
    }
    const accepted = outcome === "accepted";
    p.call("volumeRayReply", base, 3, base.mprSendSeq, accepted ? drawn : failed);
    if (accepted) {
      expect(base.mprMode).toBe("ray");
      expect(base.mprFusion).toBeNull();
      expect(release).toHaveBeenCalledExactlyOnceWith(base, fusion, 13n);
      expect(refuse).not.toHaveBeenCalled();
    } else {
      expect(base.mprMode).toBe("axial");
      expect(base.mprFacts).toBe(oldFacts);
      expect(base.mprFusion).toBe(fusion);
      expect(release).not.toHaveBeenCalled();
      // The second argument says whether a drawn 3D view stays, F-120.
      expect(refuse).toHaveBeenCalledExactlyOnceWith(failed, false);
    }
  });

  it.each(["base", "overlay"])("does not pair a live %s with a pending between-slice selection", (source) => {
    const sentence = vi.fn();
    const { p, base, overlay, messages } = setup([], { volumeRefuseSentence: sentence });
    Object.assign(source === "base" ? base : overlay, { mprBetween: { index: null } });

    p.call("volumeFusionEnter", base, overlay);
    expect(base.mprFusion).toBeNull();
    expect(messages).toEqual([]);
    expect(sentence).toHaveBeenCalledExactlyOnceWith({ name: "fractional-plane" });
  });

  it("refreshes the linked overlay's controls when the pair claims and releases it", () => {
    const syncVolumeBar = vi.fn();
    const { p, base, overlay } = setup([], { syncVolumeBar });
    Object.assign(overlay.dom, { mprBar: {} });
    p.call("volumeFusionEnter", base, overlay);
    expect(syncVolumeBar.mock.calls).toEqual([[base], [overlay]]);
    syncVolumeBar.mockClear();

    p.call("volumeFusionLeave", base, false);
    expect(syncVolumeBar.mock.calls).toEqual([[base], [overlay]]);
  });

  it("uses the committed remote source and rejects a late pair after an exact cohort replacement", () => {
    const { p, base, overlay, messages, prepared, serial } = setup();
    const remote = displayedRemote(base);
    p.call("volumeFusionEnter", base, overlay);
    const pair = { back: { series: 51, residencyId: 11 }, front: { series: 7, residencyId: 13 } };
    expect(messages[0]?.message).toEqual({ kind: "fusion-prepare", id: 1, viewport: 0, generation: 3, ...pair });
    remote.cohort = { ...remote.cohort };
    messages[0]?.done?.({ ...prepared, ...pair });
    expect(messages[1]?.message).toEqual({ kind: "fusion-release", id: 2, viewport: 0, generation: 3, serial });
    expect(messages).toHaveLength(2);
    expect(base.mprFusion).toBeNull();
    expect(base.mprResidency).toBe(11);

    p.call("volumeFusionEnter", base, overlay);
    messages[2]?.done?.({ ...prepared, id: 3, ...pair });
    p.call("volumeFusionFlush", base);
    expect(messages[3]?.message).toMatchObject({ kind: "fusion", serial,
      back: { ...pair.back, centre: 2, width: 2, invert: 1 }, front: { ...pair.front, centre: 35, invert: 0 } });
  });

  it.each(["opening", "aborted", "stale membership"])("refuses a remote base with %s before allocating the pair", (variant) => {
    const { p, base, overlay, messages } = setup();
    const remote = displayedRemote(base);
    if (variant === "opening") remote.shown = false;
    else if (variant === "aborted") remote.cohort.controller.abort();
    else remote.cohort.cells.set(base, base.mprGeneration + 1);
    p.call("volumeFusionEnter", base, overlay);
    expect(messages).toEqual([]);
    expect(base.mprFusion).toBeNull();
    expect(base.mprResidency).toBe(11);
  });

  it("refuses a folder copy of the held remote series before reading its bytes", () => {
    const file = { arrayBuffer: vi.fn() };
    const identity = { studyUid: "2.25.254.1", seriesUid: "2.25.254.2" };
    const copy = { key: "copy", images: [{ file, info: identity }] };
    const { p, base, messages } = setup([], { seriesByKey: new Map([["copy", copy]]) });
    displayedRemote(base);
    p.call("volumeFusionEnter", base, null, "copy");
    expect(messages).toEqual([]);
    expect(file.arrayBuffer).not.toHaveBeenCalled();
    expect(base.mprFusion).toBeNull();
  });

  it("validates a directly selected remote overlay against the held remote base rather than its hidden folder metadata", () => {
    const selected = { identity: { studyUid: "2.25.254.1", seriesUid: "2.25.254.4", instanceUid: "2.25.254.5" } };
    const provider = { readStagedInfo: () => selected, searchVolumeInstances: vi.fn(() => new Promise(() => undefined)) };
    const { p, base, messages } = setup([], {
      remoteProvider: provider, remoteEpoch: 8, remoteStagedMeta: selected,
      seriesOf: () => ({ images: [{ info: { studyUid: "2.25.999", seriesUid: "2.25.999.1" } }] }),
    });
    displayedRemote(base);
    p.call("volumeFusionSelectRemote", base);
    expect(provider.searchVolumeInstances).toHaveBeenCalledWith("2.25.254.1", "2.25.254.4", expect.objectContaining({ offset: 0 }));
    p.call("volumeFusionLeave", base, true);
    expect(messages).toEqual([{ message: { kind: "remote-discard", id: 1, series: 27 }, transfer: null, done: null }]);
  });

  it("keeps the prior fit on a stale resize receipt and accepts the same preferred box on a matched retry", () => {
    const { p, base, overlay, messages, prepared, drawn } = setup();
    p.call("volumeFusionEnter", base, overlay);
    messages[0]?.done?.(prepared);
    p.call("volumeFusionFlush", base);
    messages[1]?.done?.(drawn);
    const fusion = base.mprFusion as unknown as { extent: unknown; preferredExtent: unknown; presentation: unknown };
    const initial = fusion.presentation;
    const preferred = { width: 220, height: 180, dpr: 2 };
    fusion.preferredExtent = preferred;
    p.call("volumeFusionFlush", base);
    expect(messages[2]?.message).toMatchObject({ kind: "fusion", extent: preferred });
    messages[2]?.done?.({ ...drawn, id: 3, extent: [440, 361] });
    expect(fusion.presentation).toBe(initial);
    expect(fusion.extent).toEqual({ width: 300, height: 220, dpr: 1 });
    expect(base.mprSentWidth).toBe(300);
    fusion.preferredExtent = preferred;
    p.call("volumeFusionFlush", base);
    expect(messages[3]?.message).toMatchObject({ kind: "fusion", extent: preferred });
    messages[3]?.done?.({ ...drawn, id: 4, extent: [440, 360] });
    expect(fusion.extent).toEqual(preferred);
    expect(fusion.presentation).not.toBe(initial);
    expect(base.mprSentWidth).toBe(220);
    expect(overlay.mprSentWidth).toBe(300);
    expect(base.mprPlaneDirty).toBe(false);
  });

  it("does not queue a duplicate layout during an in-flight resize and can offer it afterward", () => {
    const extent = { width: 220, height: 110, dpr: 1 };
    const fusion = { applied: {}, aspect: 2, extent: { width: 300, height: 150, dpr: 1 },
      resizeInFlight: extent as typeof extent | null, preferredExtent: null };
    const layout = vi.fn();
    const p = page(["volumeLayout", "volumeFusionSameExtent"], {
      window: { devicePixelRatio: 1 }, volumeSchedule: layout, leavePointerFor: vi.fn(),
    });
    const vp = { mprFusion: fusion, mprCanvas: { style: {} }, dom: { cell: { getBoundingClientRect: () => extent } } };
    p.call("volumeLayout", vp);
    expect(fusion.preferredExtent).toBeNull();
    expect(layout).not.toHaveBeenCalled();
    fusion.resizeInFlight = null;
    p.call("volumeLayout", vp);
    expect(fusion.preferredExtent).toEqual(extent);
    expect(layout).toHaveBeenCalledOnce();
  });

  it("retrieves a panel-selected DICOMweb overlay without consuming its body or relinking the base", async () => {
    const identity = { studyUid: "2.25.254.1", seriesUid: "2.25.254.3", instanceUid: "2.25.254.5" };
    const other = { ...identity, instanceUid: "2.25.254.4" };
    const staged = { identity };
    const provider = {
      readStagedInfo: vi.fn(() => staged), takeStagedInstance: vi.fn(),
      searchVolumeInstances: vi.fn((_study: string, _series: string, { offset }: { offset: number }) =>
        Promise.resolve({ rows: offset ? [] : [identity, other] })),
      retrieveVolumeSlices: vi.fn(async (instances: (typeof identity)[], _signal: AbortSignal,
        publish: (entry: { identity: typeof identity; body: ArrayBuffer; boundary: string }) => Promise<void>) => {
        for (const identity of instances) await publish({ identity, body: new ArrayBuffer(4), boundary: "bounded" });
      }),
    };
    const { p, base, messages, prepared, serial } = setup([], {
      remoteProvider: provider, remoteEpoch: 8, remoteStagedMeta: staged,
      seriesOf: () => ({ images: [{ info: { studyUid: identity.studyUid, seriesUid: "2.25.254.2" } }] }),
    });
    p.call("volumeFusionSelectRemote", base);
    for (const [index, identified] of [other, identity].entries()) {
      const id = index + 1;
      await vi.waitFor(() => expect(messages[index]?.message).toMatchObject({ kind: "remote-bytes", id,
        index, series: 27, expected: [identified.studyUid, identified.seriesUid, identified.instanceUid] }));
      messages[index]?.done?.({ kind: "status", id, ok: true, series: 27, index });
    }
    await vi.waitFor(() => expect(messages[2]?.message).toEqual({ kind: "fusion-prepare", id: 3, viewport: 0,
      generation: 3, initialFrontWindow: true, back: { series: 5, residencyId: 11 }, front: { series: 27, residencyId: 0 } }));
    expect(provider.takeStagedInstance).not.toHaveBeenCalled();
    const window = { centre: 35, width: 2, invert: 0, function: 2 };
    messages[2]?.done?.({ ...prepared, id: 3, front: { series: 27, residencyId: 43 }, initialFrontWindow: window });
    p.call("volumeFusionFlush", base);
    expect(messages[3]?.message).toMatchObject({ kind: "fusion", serial,
      back: { series: 5, residencyId: 11, centre: 2 }, front: { series: 27, residencyId: 43, ...window } });
    expect(base.mprResidency).toBe(11);
  });

  it.each(["wrong study", "same series", "retired panel stage"])("refuses %s before remote fusion staging", (variant) => {
    const identity = { studyUid: "2.25.254.1", seriesUid: "2.25.254.3", instanceUid: "2.25.254.5" };
    const staged = { identity };
    const provider = { readStagedInfo: () => variant === "retired panel stage" ? null : staged };
    const sentence = vi.fn();
    const { p, base, messages } = setup([], {
      remoteProvider: provider, remoteEpoch: 8, remoteStagedMeta: staged, volumeSentence: sentence,
      seriesOf: () => ({ images: [{ info: {
        studyUid: variant === "wrong study" ? "2.25.254.2" : identity.studyUid,
        seriesUid: variant === "same series" ? identity.seriesUid : "2.25.254.2",
      } }] }),
    });
    p.call("volumeFusionSelectRemote", base);
    expect(messages).toEqual([]);
    expect(base.mprFusion).toBeNull();
    expect(sentence).toHaveBeenCalledOnce();
  });

  it("cancels only the detached DICOMweb stage when the base leaves before inventory returns", async () => {
    const identity = { studyUid: "2.25.254.1", seriesUid: "2.25.254.3", instanceUid: "2.25.254.5" };
    const staged = { identity };
    let admit: (reply: { rows: (typeof identity)[] }) => void = () => undefined;
    const pending = new Promise<{ rows: (typeof identity)[] }>((resolve) => { admit = resolve; });
    const provider = {
      readStagedInfo: () => staged,
      searchVolumeInstances: vi.fn<(study: string, series: string, options: { signal: AbortSignal }) => typeof pending>(() => pending),
      retrieveVolumeSlices: vi.fn(),
    };
    const { p, base, messages } = setup([], {
      remoteProvider: provider, remoteEpoch: 8, remoteStagedMeta: staged,
      seriesOf: () => ({ images: [{ info: { studyUid: identity.studyUid, seriesUid: "2.25.254.2" } }] }),
    });
    p.call("volumeFusionSelectRemote", base);
    const signal = provider.searchVolumeInstances.mock.calls[0]?.[2].signal;
    expect(signal?.aborted).toBe(false);
    p.call("volumeFusionLeave", base, true);
    expect(signal?.aborted).toBe(true);
    admit({ rows: [identity, { ...identity, instanceUid: "2.25.254.4" }] });
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(messages.map(({ message }) => message)).toEqual([{ kind: "remote-discard", id: 1, series: 27 }]);
    expect(provider.retrieveVolumeSlices).not.toHaveBeenCalled();
    expect(base.mprResidency).toBe(11);
    expect(base.mprPlaneDirty).toBe(false);
  });

  it("claims, writes and consumes the exact detached key without relinking the settled base", async () => {
    const buffers = [new ArrayBuffer(3), new ArrayBuffer(5)];
    const files = buffers.map((buffer) => ({ arrayBuffer: vi.fn(() => Promise.resolve(buffer)) }));
    const { p, base, overlay, messages, serial, prepared, drawn } = setup(files);
    const owner = { viewport: 0, generation: 3, series: 27 };
    const claim = 0x1234_5678_9abc_def0n;
    p.call("volumeFusionEnter", base, null, "folder");
    expect(messages[0]?.message).toEqual({ kind: "fusion-local-claim", id: 1, ...owner });
    expect(files[0]?.arrayBuffer).not.toHaveBeenCalled();
    messages[0]?.done?.({ kind: "status", id: 1, ok: true, ...owner, claim });
    for (const [index, buffer] of buffers.entries()) {
      const id = index + 2;
      await vi.waitFor(() => expect(messages[index + 1]?.message).toEqual({
        kind: "fusion-local-bytes", id, ...owner, claim, index, buffer,
      }));
      expect(messages[index + 1]?.transfer).toEqual([buffer]);
      if (index === 0) expect(files[1]?.arrayBuffer).not.toHaveBeenCalled();
      messages[index + 1]?.done?.({ kind: "status", id, ok: true, ...owner, claim, index });
    }
    await vi.waitFor(() => expect(messages[3]?.message).toEqual({
      kind: "fusion-prepare", id: 4, viewport: 0, generation: 3,
      back: { series: 5, residencyId: 11 }, front: { series: 27, residencyId: 0, claim },
    }));
    const front = { series: 27, residencyId: 43 };
    messages[3]?.done?.({ ...prepared, id: 4, front });
    p.call("volumeFusionFlush", base);
    expect(messages[4]?.message).toMatchObject({ kind: "fusion", id: 5, serial,
      front: { ...front, centre: 35, width: 2 }, back: { series: 5, residencyId: 11 } });
    expect(messages[4]?.message.front).not.toHaveProperty("claim");
    messages[4]?.done?.({ ...drawn, id: 5, front });
    expect(base.mprFusion?.applied?.front).toMatchObject({ centre: 35, width: 2 });
    expect(base.mprResidency).toBe(11);
    expect(overlay.mprResidency).toBe(13);
    p.call("volumeFusionLeave", base, true);
    expect(messages[5]?.message).toEqual({ kind: "fusion-release", id: 6, viewport: 0, generation: 3, serial });
    expect(messages).toHaveLength(6);
  });

  it("cancels an old claim received after abandoning the source and advancing the generation", async () => {
    const file = { arrayBuffer: vi.fn(() => Promise.resolve(new ArrayBuffer(3))) };
    const { p, base, messages } = setup([file]);
    p.call("volumeFusionEnter", base, null, "folder");
    p.call("volumeFusionLeave", base, true);
    base.mprGeneration = 4;
    p.call("volumeFusionEnter", base, null, "folder");
    expect(messages[1]?.message).toEqual({ kind: "fusion-local-claim", id: 2, viewport: 0, generation: 4, series: 28 });
    messages[0]?.done?.({ kind: "status", id: 1, ok: true, viewport: 0, generation: 3, series: 27, claim: 89n });
    await vi.waitFor(() => expect(messages[2]?.message).toEqual({
      kind: "fusion-local-cancel", id: 3, viewport: 0, generation: 3, series: 27, claim: 89n,
    }));
    expect(file.arrayBuffer).not.toHaveBeenCalled();
    expect(base.mprFusion).not.toBeNull();
  });

  it("cancels a known lease while a file read is in progress and drops its late bytes", async () => {
    let resolveRead: ((buffer: ArrayBuffer) => void) | undefined;
    const held = new Promise<ArrayBuffer>((resolve) => { resolveRead = resolve; });
    const file = { arrayBuffer: vi.fn(() => held) };
    const { p, base, messages } = setup([file]);
    p.call("volumeFusionEnter", base, null, "folder");
    messages[0]?.done?.({ kind: "status", id: 1, ok: true, viewport: 0, generation: 3, series: 27, claim: 89n });
    await vi.waitFor(() => expect(file.arrayBuffer).toHaveBeenCalledTimes(1));
    p.call("volumeFusionLeave", base, true);
    expect(messages[1]?.message).toEqual({ kind: "fusion-local-cancel", id: 2, viewport: 0, generation: 3, series: 27, claim: 89n });
    resolveRead?.(new ArrayBuffer(3));
    await new Promise<void>((resolve) => setTimeout(resolve, 0));
    expect(messages).toHaveLength(2);
  });

  it("releases the exact prepared ticket if cancellation races native claim consumption", async () => {
    const buffer = new ArrayBuffer(3);
    const { p, base, messages, prepared, serial } = setup([{ arrayBuffer: () => Promise.resolve(buffer) }]);
    const owner = { viewport: 0, generation: 3, series: 27 };
    p.call("volumeFusionEnter", base, null, "folder");
    messages[0]?.done?.({ kind: "status", id: 1, ok: true, ...owner, claim: 89n });
    await vi.waitFor(() => expect(messages[1]?.message.kind).toBe("fusion-local-bytes"));
    messages[1]?.done?.({ kind: "status", id: 2, ok: true, ...owner, claim: 89n, index: 0 });
    await vi.waitFor(() => expect(messages[2]?.message.kind).toBe("fusion-prepare"));
    p.call("volumeFusionLeave", base, true);
    expect(messages[3]?.message).toEqual({ kind: "fusion-local-cancel", id: 4, ...owner, claim: 89n });
    messages[2]?.done?.({ ...prepared, id: 3, front: { series: 27, residencyId: 43 } });
    expect(messages[4]?.message).toEqual({ kind: "fusion-release", id: 5, viewport: 0, generation: 3, serial });
    expect(messages).toHaveLength(5);
    expect(base.mprFusion).toBeNull();
  });

  it("handles an unavailable detached claim before reading a file or asking for its window", async () => {
    const file = { arrayBuffer: vi.fn(() => Promise.resolve(new ArrayBuffer(3))) };
    const { p, base, messages, fileWindow, refuse } = setup([file]);
    p.call("volumeFusionEnter", base, null, "folder");
    const rejection = { kind: "status", id: 1, ok: false, name: "tier-c-unavailable" };
    messages[0]?.done?.(rejection);
    await vi.waitFor(() => expect(refuse).toHaveBeenCalledExactlyOnceWith(rejection));
    expect(fileWindow).not.toHaveBeenCalled();
    expect(file.arrayBuffer).not.toHaveBeenCalled();
    expect(messages).toHaveLength(1);
    expect(base.mprFusion).toBeNull();
  });

  it("cancels a detached claim on a refused write and keeps the prior ordinary plane", async () => {
    const buffer = new ArrayBuffer(3);
    const { p, base, messages, layout, refuse } = setup([{ arrayBuffer: () => Promise.resolve(buffer) }]);
    const owner = { viewport: 0, generation: 3, series: 27 };
    p.call("volumeFusionEnter", base, null, "folder");
    messages[0]?.done?.({ kind: "status", id: 1, ok: true, ...owner, claim: 89n });
    await vi.waitFor(() => expect(messages[1]?.message.kind).toBe("fusion-local-bytes"));
    const rejection = { kind: "status", id: 2, ok: false, name: "fusion-budget" };
    messages[1]?.done?.(rejection);
    await vi.waitFor(() => expect(messages[2]?.message).toEqual({ kind: "fusion-local-cancel", id: 3, ...owner, claim: 89n }));
    expect(base.mprFusion).toBeNull();
    expect(base.mprFacts).toEqual({ width: 32, height: 16 });
    expect(layout).not.toHaveBeenCalled();
    expect(refuse).toHaveBeenCalledExactlyOnceWith(rejection);
    expect(messages).toHaveLength(3);
  });

  it("names oblique fusion refusal before staging and preserves the held geometry", () => {
    const file = { arrayBuffer: vi.fn() };
    const detached = { key: "folder", images: [{ file }] };
    const { p, base, messages, refuse, syncFusion, layout } = setup([], {
      seriesByKey: new Map([["folder", detached]]),
    });
    Object.assign(base, { mprMode: "oblique", mprShownStamp: { mode: 4, index: 4 } });
    const stamp = base.mprShownStamp;
    const facts = base.mprFacts;
    p.call("volumeFusionEnter", base, null, "folder");
    expect(refuse).toHaveBeenCalledExactlyOnceWith({ name: "fusion-geometry" });
    expect(syncFusion).toHaveBeenCalledExactlyOnceWith(base);
    expect(messages).toEqual([]);
    expect(file.arrayBuffer).not.toHaveBeenCalled();
    expect(layout).not.toHaveBeenCalled();
    expect(base.mprFusion).toBeNull();
    expect(base.mprShownStamp).toBe(stamp);
    expect(base.mprFacts).toBe(facts);
    expect(base.mprResidency).toBe(11);
  });

  it("adopts both held sources without staging or constructing and waits for exact applied facts", () => {
    const { p, base, overlay, messages, layout, prepared, drawn, serial, pair } = setup();
    p.call("volumeFusionEnter", base, overlay);
    expect(messages[0]?.message).toEqual({ kind: "fusion-prepare", id: 1, viewport: 0, generation: 3, ...pair });
    expect(p.call("volumeFusionFlush", base)).toBe(true);
    expect(messages).toHaveLength(1);
    messages[0]?.done?.(prepared);
    expect(base.mprFusion?.applied).toBeNull();
    p.call("volumeFusionSetting", base, "front", "opacity", 0.25);
    p.call("volumeFusionSetting", base, "front", "opacity", 0.75);
    expect(p.call("volumeFusionFlush", base)).toBe(true);
    expect(messages[1]?.message).toEqual({
      kind: "fusion", id: 2, viewport: 0, generation: 3, serial, mode: 1, index: 4,
      back: { ...pair.back, centre: 2, width: 2, opacity: 1, invert: 0, function: 0, preset: 0 },
      front: { ...pair.front, centre: 35, width: 2, opacity: 0.75, invert: 0, function: 0, preset: 0 },
    });
    expect(layout).not.toHaveBeenCalled();
    messages[1]?.done?.(drawn);
    expect(base.mprFusion?.applied).toMatchObject({ back: { opacity: 1 }, front: { opacity: 0.75 } });
    expect(layout).toHaveBeenCalledExactlyOnceWith(base);
    expect(overlay.mprResidency).toBe(13);
    expect(overlay.mprFusion).toBeNull();
    p.call("volumeFusionSourceLeaving", overlay);
    expect(base.mprFusion).toBeNull();
    expect(base.mprPlaneDirty).toBe(true);
    expect(messages[2]?.message).toEqual({ kind: "fusion-release", id: 3, viewport: 0, generation: 3, serial });
  });

  it("releases only the fused pair when its linked local overlay file is forgotten", () => {
    const forgotten = {};
    const unrelated = {};
    const leaveCell = vi.fn();
    const records = new Map([
      ["overlay", { images: [{ file: {} }, { file: forgotten }] }],
      ["base", { images: [{ file: unrelated }] }],
    ]);
    const { p, base, overlay, messages, prepared, drawn, serial } = setup([], {
      seriesByKey: records, volumeLeaveCell: leaveCell,
    });
    const remote = displayedRemote(base);
    const pair = { back: { series: 51, residencyId: 11 }, front: { series: 7, residencyId: 13 } };
    p.call("volumeFusionEnter", base, overlay);
    messages[0]?.done?.({ ...prepared, ...pair });
    p.call("volumeFusionFlush", base);
    messages[1]?.done?.({ ...drawn, ...pair });
    const held = base.mprFusion;
    expect(held?.presentation).toBeTruthy();

    p.call("volumeFusionForgetFile", unrelated);
    expect(base.mprFusion).toBe(held);
    expect(messages).toHaveLength(2);
    expect(leaveCell).not.toHaveBeenCalled();

    p.call("volumeFusionForgetFile", forgotten);
    expect(base.mprFusion).toBeNull();
    expect(base.mprPlaneDirty).toBe(true);
    expect(messages[2]?.message).toEqual({ kind: "fusion-release", id: 3, viewport: 0, generation: 3, serial });
    expect(leaveCell).toHaveBeenCalledExactlyOnceWith(overlay);
    expect(base).toMatchObject({ mprRemote: remote, mprResidency: 11 });
  });

  it("batches the two sets of actual control values into one draw and idles on a wire-equal repeat", () => {
    const { p, base, overlay, messages, prepared, drawn, pair } = setup();
    p.call("volumeFusionEnter", base, overlay);
    messages[0]?.done?.(prepared);
    const control = (side: string, field: string, values: object, type = "change") =>
      p.call("volumeFusionControl", base, { dataset: { fusionSide: side } }, {
        type, target: { dataset: { fusionField: field }, ...values },
      });
    control("back", "centre", { type: "number", valueAsNumber: 12.3 }, "input");
    control("back", "centre", { type: "number", valueAsNumber: 12.3 });
    control("back", "width", { type: "number", valueAsNumber: 9 });
    control("back", "function", { tagName: "SELECT", value: "1" });
    control("back", "opacity", { type: "range", valueAsNumber: 0.7 }, "input");
    control("front", "centre", { type: "number", valueAsNumber: -4 });
    control("front", "function", { tagName: "SELECT", value: "2" });
    control("front", "invert", { type: "checkbox", checked: true });
    control("front", "preset", { tagName: "SELECT", value: "1" });
    expect(messages).toHaveLength(1);
    p.call("volumeFusionFlush", base);
    expect(messages).toHaveLength(2);
    expect(messages[1]?.message).toMatchObject({
      back: { ...pair.back, centre: 12.3, width: 9, function: 1, opacity: 0.7, invert: 0, preset: 0 },
      front: { ...pair.front, centre: -4, width: 2, function: 2, opacity: 0.5, invert: 1, preset: 1 },
    });
    messages[1]?.done?.(drawn);
    control("back", "centre", { type: "number", valueAsNumber: Math.fround(12.3) });
    control("front", "preset", { tagName: "SELECT", value: "0" });
    control("front", "preset", { tagName: "SELECT", value: "1" });
    p.call("volumeFusionFlush", base);
    expect(messages).toHaveLength(2);
  });

  it("restores rejected controls without dropping new edits queued during the refusal", () => {
    const { p, base, overlay, messages, prepared, drawn, refuse, syncFusion } = setup();
    p.call("volumeFusionEnter", base, overlay);
    messages[0]?.done?.(prepared);
    p.call("volumeFusionFlush", base);
    messages[1]?.done?.(drawn);
    const confirmed = base.mprFusion?.applied;
    p.call("volumeFusionSetting", base, "back", "width", 0);
    p.call("volumeFusionSetting", base, "front", "preset", 1);
    p.call("volumeFusionFlush", base);
    expect(messages[2]?.message).toMatchObject({ back: { width: 0 }, front: { preset: 1 } });
    p.call("volumeFusionSetting", base, "back", "centre", 8);
    p.call("volumeFusionSetting", base, "front", "invert", 1);
    p.call("volumeFusionFlush", base);
    expect(messages).toHaveLength(3);
    const rejected = { kind: "status", id: 3, viewport: 0, generation: 3, ok: false, name: "window" };
    messages[2]?.done?.(rejected);
    expect(refuse).toHaveBeenCalledExactlyOnceWith(rejected);
    expect(base.mprFusion?.applied).toBe(confirmed);
    expect(syncFusion).toHaveBeenCalledExactlyOnceWith(base, { back: ["width"], front: ["preset"] });
    p.call("volumeFusionFlush", base);
    expect(messages[3]?.message).toMatchObject({ back: { centre: 8, width: 2 }, front: { invert: 1, preset: 0 } });
    messages[3]?.done?.({ ...drawn, id: 4 });
    expect(base.mprFusion?.applied).toMatchObject({ back: { centre: 8, width: 2 }, front: { invert: 1, preset: 0 } });
  });

  it("maps the pointer through the fused backing rectangle and excludes its letterbox and linked cursor", () => {
    const p = page(["volumePoint", "volumeUnturnPoint", "volumeTurnAbout", "cursorSourceKind", "cursorTargetKind"], {
      cellShown: () => true,
    });
    const vp = {
      cell: 0, rotation: 0, mprFacts: { width: 32, height: 32 },
      mprCanvas: { width: 400, height: 200, offsetLeft: 10, offsetTop: 10, offsetWidth: 200, offsetHeight: 100 },
      dom: { cell: { getBoundingClientRect: () => ({ left: 15, top: 20, width: 220, height: 120 }) } },
      mprFusion: { presentation: { width: 2, height: 2, rect: [100, 50, 200, 100] } },
    };
    expect(p.call("volumePoint", vp, { clientX: 150, clientY: 67.5 })).toEqual({ x: 1.5, y: 0.5, width: 2, height: 2 });
    expect(p.call("volumePoint", vp, { clientX: 74.9, clientY: 67.5 })).toBeNull();
    expect(p.call("volumePoint", vp, { clientX: 175, clientY: 67.5 })).toBeNull();
    expect(p.call("cursorSourceKind", vp)).toBeNull();
    expect(p.call("cursorTargetKind", vp, 1)).toBeNull();
  });

  it("sends only the latest fusion pixel per frame and formats the exact scalar reply", () => {
    const { p, base, overlay, messages, prepared, drawn, pair, serial, paintValue, valueState } = setup();
    p.call("volumeFusionEnter", base, overlay);
    messages[0]?.done?.(prepared);
    p.call("volumeFusionFlush", base);
    messages[1]?.done?.(drawn);
    p.call("volumeFusionQueueProbe", base, 2, 0);
    p.call("volumeFusionQueueProbe", base, 0, 0);
    p.call("volumeFusionQueueProbe", base, 1, 0);
    expect(messages).toHaveLength(2);
    p.call("volumeFusionFlush", base);
    const identity = { viewport: 0, generation: 3, serial, mode: 1, index: 4, column: 1, row: 0, ...pair };
    expect(messages[2]?.message).toEqual({ kind: "fusion-probe", id: 3, ...identity });
    messages[2]?.done?.({ kind: "fusionProbe", id: 3, ok: true, ...identity, point: [1, 0, 2], backValue: 1, frontValue: 35 });
    expect(valueState).toMatchObject({ shown: "Base 1  Overlay 35  (1.00, 0.00, 2.00)", shownColumn: 1, shownRow: 0 });
    expect(paintValue).toHaveBeenCalledTimes(1);
    p.call("volumeFusionQueueProbe", base, 1, 0);
    p.call("volumeFusionFlush", base);
    expect(messages).toHaveLength(3);
  });

  it("drops old or mismatched probes and shows named refusals only for the current selection", () => {
    const { p, base, overlay, messages, prepared, drawn, pair, serial, paintValue, valueState } = setup();
    p.call("volumeFusionEnter", base, overlay);
    messages[0]?.done?.(prepared);
    p.call("volumeFusionFlush", base);
    messages[1]?.done?.(drawn);
    const probe = { viewport: 0, generation: 3, serial, mode: 1, index: 4, ...pair,
      kind: "fusionProbe", ok: true, point: [1, 0, 2], backValue: 1, frontValue: null };
    p.call("volumeFusionQueueProbe", base, 1, 0);
    p.call("volumeFusionFlush", base);
    p.call("volumeFusionQueueProbe", base, 0, 1);
    p.call("volumeFusionFlush", base);
    messages[2]?.done?.({ ...probe, id: 3, column: 1, row: 0 });
    messages[3]?.done?.({ ...probe, id: 4, column: 0, row: 1, front: { ...pair.front, residencyId: 99 } });
    expect(paintValue).not.toHaveBeenCalled();
    p.call("volumeFusionQueueProbe", base, 1, 1);
    p.call("volumeFusionFlush", base);
    messages[4]?.done?.({ ...probe, id: 5, column: 1, row: 1 });
    expect(valueState.shown).toBe("Base 1  Overlay absent  (1.00, 0.00, 2.00)");
    p.call("volumeFusionQueueProbe", base, 0, 0);
    p.call("volumeFusionFlush", base);
    messages[5]?.done?.({ kind: "status", id: 6, ok: false, viewport: 0, generation: 3, name: "fusion-not-presented" });
    expect(valueState).toMatchObject({ shown: "fusion-not-presented", shownColumn: 0, shownRow: 0 });
    p.call("volumeFusionQueueProbe", base, 0, 1);
    p.call("volumeFusionFlush", base);
    overlay.mprGeneration += 1;
    messages[6]?.done?.({ ...probe, id: 7, column: 0, row: 1 });
    expect(valueState.shown).toBe("");
    expect(paintValue).toHaveBeenCalledTimes(2);
  });

  it("accepts full absence as ready and refuses invalid coverage while retaining committed facts", () => {
    const { p, base, overlay, messages, prepared, drawn, refuse } = setup();
    p.call("volumeFusionEnter", base, overlay);
    messages[0]?.done?.(prepared);
    p.call("volumeFusionFlush", base);
    messages[1]?.done?.({ ...drawn, absentFront: 4 });
    const getPresented = () => base.mprFusion?.presentation;
    const held = getPresented();
    expect(held).toEqual({ ready: true, width: 2, height: 2, rect: [0, 35, 300, 150], absentBack: 0, absentFront: 4 });
    p.call("volumeFusionSetting", base, "front", "opacity", 0.25);
    p.call("volumeFusionFlush", base);
    messages[2]?.done?.({ ...drawn, id: 3, absentFront: 5 });
    expect(refuse).toHaveBeenCalledExactlyOnceWith({ name: "fusion-not-presented" });
    expect(getPresented()).toBe(held);
    expect(p.call("volumeFusionPresentation", { ...drawn, ready: false })).toBeNull();
    expect(p.call("volumeFusionPresentation", { ...drawn, absentBack: 0.5 })).toBeNull();
  });

  it("keeps keyboard navigation on the fusion opacity and invert inputs", () => {
    const p = page(["typingTarget"]);
    for (const type of ["range", "checkbox"]) {
      const target = { tagName: "INPUT", type, hasAttribute: (name: string) => name === "data-fusion-field" };
      expect(p.call("typingTarget", { target })).toBe(true);
      expect(p.call("typingTarget", { target: { tagName: "INPUT", type } })).toBe(false);
    }
  });

  it("gives only the named 3D Depth range its keyboard input", () => {
    const p = page(["typingTarget"]);
    const range = { tagName: "INPUT", type: "range" };
    const depth = { ...range, hasAttribute: (name: string) => name === "data-ray-depth" };
    expect(p.call("typingTarget", { target: depth })).toBe(true);
    expect(p.call("typingTarget", { target: range })).toBe(false);
  });

  it("flushes fusion and the companion ordinary plane in the same frame", () => {
    const { p, base, overlay, messages, ordinaryPlane, prepared } = setup();
    p.call("volumeFusionEnter", base, overlay);
    messages[0]?.done?.(prepared);
    base.mprPlaneDirty = true;
    overlay.mprPlaneDirty = true;
    p.call("volumeFlush");
    expect(messages.map(({ message }) => message.kind)).toEqual(["fusion-prepare", "fusion", "status"]);
    expect(ordinaryPlane).toHaveBeenCalledExactlyOnceWith(overlay);
    expect(base.mprPlaneDirty).toBe(true);
    expect(overlay.mprPlaneDirty).toBe(false);
  });

  it("only releases a late prepare ticket back to its original worker and generation", () => {
    const { p, base, overlay, messages, prepared, serial } = setup();
    p.call("volumeFusionEnter", base, overlay);
    p.call("volumeFusionLeave", base, true);
    expect(messages).toHaveLength(1);
    messages[0]?.done?.(prepared);
    expect(messages[1]?.message).toEqual({ kind: "fusion-release", id: 2, viewport: 0, generation: 3, serial });
    expect(base.mprFusion).toBeNull();

    const switched = setup();
    switched.p.call("volumeFusionEnter", switched.base, switched.overlay);
    switched.p.context.volumeWorker = {};
    switched.messages[0]?.done?.(switched.prepared);
    expect(switched.messages).toHaveLength(1);
    expect(switched.base.mprFusion).toBeNull();
  });

  it("refuses mismatched draw facts and preserves the unchanged ordinary view", () => {
    const { p, base, overlay, messages, layout, refuse, prepared, drawn } = setup();
    p.call("volumeFusionEnter", base, overlay);
    messages[0]?.done?.(prepared);
    p.call("volumeFusionFlush", base);
    messages[1]?.done?.({ ...drawn, front: { series: 7, residencyId: 14 } });
    expect(base.mprFusion).toBeNull();
    expect(base.mprFacts).toEqual({ width: 32, height: 16 });
    expect(layout).not.toHaveBeenCalled();
    expect(refuse).toHaveBeenCalledExactlyOnceWith({ name: "fusion-not-presented" });
    expect(messages[2]?.message.kind).toBe("fusion-release");
  });
});

describe("F251 and F261 mode ownership", () => {
  it("keeps the selected or in-flight overlay on its own cell", () => {
    const send = vi.fn(() => true);
    const refuse = vi.fn();
    const view = {
      cell: 0, mprMode: "acquired", mprGeneration: 4, mprResidency: 11,
      mprExtents: [4, 4, 6], mprFacts: {}, mprThicknessMm: 0, mprIndex: 1,
      mprShownStamp: { mode: 0, index: 1 }, mprShownSnap: { mode: "acquired" },
      mprBetween: null as null | { index: number | null },
      mprSeg: { selected: true, generation: 4, residencyId: 11 } as null | {
        selected: boolean; generation: number; residencyId: number;
      },
    };
    const peer = { ...view, cell: 1, mprResidency: 12, mprSeg: null };
    const p = page(["volumeBetweenToggle", "volumeAxisExtent", "canChangeMprSeg", "volumeBetweenOwns"], {
      volumeSend: send, volumeRefuseSentence: refuse, syncVolumeBar: vi.fn(), clearCursor: vi.fn(),
      viewports: [view, peer], volumeNextId: 1, volumeViewportSeries: () => 13, remoteOwns: () => false,
    });

    p.call("volumeBetweenToggle", view, true);
    expect(refuse).toHaveBeenLastCalledWith({ name: "seg-mode" });
    expect(view.mprBetween).toBeNull();
    expect(send).not.toHaveBeenCalled();

    view.mprSeg = null;
    p.context.acquiredSegJob = { mpr: true, vp: view, generation: 4, residencyId: 11 };
    p.call("volumeBetweenToggle", view, true);
    expect(refuse).toHaveBeenCalledTimes(2);
    expect(view.mprBetween).toBeNull();
    expect(send).not.toHaveBeenCalled();

    p.call("volumeBetweenToggle", peer, true);
    expect(send).toHaveBeenCalledOnce();
    expect(peer.mprBetween).toEqual({ index: null });
    expect(p.call("canChangeMprSeg", peer)).toBe(false);
    expect(p.call("canChangeMprSeg", view)).toBe(true);

    p.context.acquiredSegJob = { mpr: true, vp: view, generation: 3, residencyId: 11 };
    p.call("volumeBetweenToggle", view, true);
    expect(send).toHaveBeenCalledTimes(2);
    expect(view.mprBetween).toEqual({ index: null });
    expect(p.call("canChangeMprSeg", view)).toBe(false);
  });
});

describe("F261 acquired spatial controls", () => {
  it.each(["base", "overlay"])("keeps Between slices out of the %s of a pending fusion pair", (role) => {
    const send = vi.fn();
    const refuse = vi.fn();
    const view = {
      cell: 0, mprMode: "acquired", mprResidency: 11, mprExtents: [4, 4, 6],
      mprThicknessMm: 0, mprIndex: 1, mprShownStamp: { mode: 0, index: 1 },
      mprBetween: null, mprFusion: role === "base" ? { applied: null } : null,
    };
    const linked = { mprFusion: role === "overlay" ? { applied: null, front: { vp: view } } : null };
    const p = page(["volumeBetweenToggle", "volumeAxisExtent"], {
      volumeSend: send, volumeRefuseSentence: refuse, syncVolumeBar: vi.fn(), viewports: [view, linked],
    });
    p.call("volumeBetweenToggle", view, true);
    expect(view.mprBetween).toBeNull();
    expect(send).not.toHaveBeenCalled();
    expect(refuse).toHaveBeenCalledExactlyOnceWith({ name: "fractional-plane" });
  });

  it("waits for the exact worker seed and keeps the whole stack position", () => {
    const sent: Array<{
      message: Record<string, unknown>;
      done: (reply: Record<string, unknown>) => void;
    }> = [];
    const schedule = vi.fn();
    const p = page([
      "volumeBetweenToggle", "volumeBetweenPosition", "volumeBetweenStep",
      "volumePlaneFields", "volumeModeWire", "volumeAxisExtent", "volumeBetweenOwns",
    ], {
      volumeNextId: 1, volumeViewportSeries: () => 12,
      volumeSend: (message: Record<string, unknown>, _transfer: unknown, done: typeof sent[number]["done"]) => {
        sent.push({ message, done });
        return true;
      },
      syncVolumeBar: vi.fn(), volumeSchedule: schedule,
      clearCursor: vi.fn(), volumeRefuseSentence: vi.fn(),
      clamp: (value: number, min: number, max: number) => Math.min(max, Math.max(min, value)),
    });
    const vp = {
      cell: 1, mprMode: "acquired", mprIndex: 0, viewIndex: 0,
      mprGeneration: 11, mprResidency: 14, mprExtents: [4, 4, 6],
      mprThicknessMm: 0, mprShownStamp: { mode: 0, index: 0 },
      mprBetween: null, mprPlaneDirty: false,
    };
    p.call("volumeBetweenToggle", vp, true);
    expect(sent[0]?.message).toEqual({
      kind: "acquired-facts", id: 1, generation: 11, series: 12, viewport: 1,
    });
    expect(p.call("volumePlaneFields", vp)).toBeNull();
    const seed = { ok: true, generation: 11, residencyId: 14, viewport: 1, acquired: { spatialIndex: 2 } };
    sent[0]?.done({ ...seed, residencyId: 13 });
    expect(p.call("volumePlaneFields", vp)).toMatchObject({ mode: 0, index: 0 });
    p.call("volumeBetweenToggle", vp, true);
    sent[0]?.done(seed);
    expect(p.call("volumePlaneFields", vp)).toBeNull();
    sent[1]?.done(seed);
    expect(p.call("volumePlaneFields", vp)).toEqual({ mode: 5, index: 2, horizontal: 0, vertical: 0 });
    for (let notch = 0; notch < 4; notch += 1) p.call("volumeBetweenStep", vp, -1);
    expect(p.call("volumePlaneFields", vp)).toMatchObject({ mode: 5, index: 0 });
    p.call("volumeBetweenStep", vp, -1);
    expect(p.call("volumePlaneFields", vp)).toMatchObject({ mode: 5, index: 0 });
    p.call("volumeBetweenToggle", vp, false);
    expect(p.call("volumePlaneFields", vp)).toMatchObject({ mode: 0, index: 0 });
    expect(vp.viewIndex).toBe(0);
  });

  it.each([
    ["active", false, { mprBetween: { index: null }, mprShownSnap: { mode: "acquired" } }],
    ["active", false, { mprBetween: null, mprShownSnap: { mode: "acquired", acquired: { spatialIndex: 0.5 } } }],
    ["peer", false, { mprBetween: { index: null }, mprShownSnap: { mode: "acquired" } }],
    ["peer", false, { mprBetween: null, mprShownSnap: { mode: "acquired", acquired: { spatialIndex: 0.5 } } }],
    ["peer", true, { mprBetween: null, mprShownSnap: { mode: "acquired", acquired: { spatialIndex: 0.5 } } }],
  ] as const)("refuses the real MPR preset before changing a fractional %s (remote preset: %s)", (owner, remote, fractional) => {
    const remoteSource = remote ? {} : undefined;
    const source = { seriesKey: "base", remoteMprSource: remoteSource };
    const otherCell = { seriesKey: "other", remoteDisplayed: remote };
    const held = owner === "active" ? source : otherCell;
    Object.assign(held, fractional);
    const refuse = vi.fn();
    const layout = vi.fn();
    const load = vi.fn((viewport: typeof otherCell, key: string) => { viewport.seriesKey = key; });
    const setMode = vi.fn();
    const leave = vi.fn();
    let click: (() => void) | undefined;
    const p = page(["volumeBetweenOwns"], {
      activeViewport: () => source, volumeEntryRefusal: () => null,
      volumeRefuseSentence: refuse, setLayout: layout, loadSeries: load, volumeSetMode: setMode,
      mprCell: (vp: unknown) => vp === otherCell, volumeLeaveCell: leave,
      remoteReadingActive: () => false,
      viewports: [source, otherCell],
      document: { getElementById: (id: string) => {
        expect(id).toBe("mpr-preset");
        return { addEventListener: (event: string, handler: () => void) => {
          expect(event).toBe("click");
          click = handler;
        } };
      } },
    });
    const registration = parsed.statements.find((node) => ts.isExpressionStatement(node) &&
      node.getText(parsed).startsWith('document.getElementById("mpr-preset").addEventListener'));
    expect(registration).toBeDefined();
    runInContext(registration!.getText(parsed), p.context);
    expect(click).toBeTypeOf("function");
    click?.();
    expect(refuse).toHaveBeenCalledExactlyOnceWith({ name: "fractional-plane" });
    expect(layout).not.toHaveBeenCalled();
    expect(load).not.toHaveBeenCalled();
    expect(setMode).not.toHaveBeenCalled();
    expect(leave).not.toHaveBeenCalled();

    // The same public handler still enters the normal preset after the
    // whole-frame reply replaces the fractional snapshot.
    Object.assign(held, { mprBetween: null, mprShownSnap: { mode: "acquired" } });
    click?.();
    expect(layout).toHaveBeenCalledExactlyOnceWith(3, 1, remoteSource);
    if (remote) {
      expect(load).not.toHaveBeenCalled();
      expect(leave).toHaveBeenCalledExactlyOnceWith(otherCell);
      expect(setMode.mock.calls).toEqual([[source, "axial", remoteSource], [otherCell, "sagittal", remoteSource]]);
    } else {
      expect(load).toHaveBeenCalledExactlyOnceWith(otherCell, "base");
      expect(leave).not.toHaveBeenCalled();
      expect(setMode.mock.calls).toEqual([[source, "axial"], [otherCell, "sagittal"]]);
    }
    expect(refuse).toHaveBeenCalledTimes(1);
  });

  it("keeps both reading roles intact when a third cell starts the MPR preset", () => {
    const current = { cell: 0, seriesKey: "held", paintedImage: {}, dom: { cell: { hidden: false } } };
    const prior = { cell: 1, remoteDisplayed: true, dom: { cell: { hidden: false } } };
    const source = { cell: 2, seriesKey: "third" };
    const loadSeries = vi.fn();
    const volumeSetMode = vi.fn();
    let click: (() => void) | undefined;
    const p = page(["volumeBetweenOwns"], {
      activeViewport: () => source, volumeEntryRefusal: () => null,
      setLayout: vi.fn(), loadSeries, volumeSetMode,
      remoteReadingSlots: { current, prior }, remoteReadingActive: () => true,
      remoteOwnerAt: (vp: unknown) => vp === prior ? {} : null,
      currentImage: () => null, viewports: [current, prior, source],
      document: { getElementById: () => ({ addEventListener: (_name: string, handler: () => void) => { click = handler; } }) },
    });
    const registration = parsed.statements.find((node) => ts.isExpressionStatement(node) &&
      node.getText(parsed).startsWith('document.getElementById("mpr-preset").addEventListener'));
    expect(registration).toBeDefined();
    runInContext(registration!.getText(parsed), p.context);
    expect(click).toBeTypeOf("function");
    click?.();
    expect(loadSeries).not.toHaveBeenCalled();
    expect(volumeSetMode).toHaveBeenCalledExactlyOnceWith(source, "coronal");
  });

  it("keeps the newest accepted facts across old fractional and whole successes in the same generation", () => {
    const layout = vi.fn();
    const refuse = vi.fn();
    const p = page(["volumePlaneReply", "volumeModeWire", "volumeWindowFnName", "mprCell"], {
      activeCell: 0, volumeRefuseSentence: refuse, volumeLayout: layout,
      syncVolumeBar: vi.fn(), paintEdges: vi.fn(), paintOverlays: vi.fn(),
    });
    const vp = {
      cell: 1, mprGeneration: 11, mprResidency: 14, mprMode: "acquired", mprSendSeq: 8,
      mprShownStamp: { mode: 0, index: 0 }, mprShownSnap: { seq: 3 },
    };
    const complete = (seq: number, spatialIndex?: number) => {
      const reply = {
        ok: true, generation: 11, viewport: 1, residencyId: 14, width: 48,
        ...(spatialIndex === undefined ? {} : {
          acquired: { spatialIndex, origin: [11, 13, spatialIndex * 10], slicePositionMm: spatialIndex * 10 },
        }),
      };
      p.call("volumePlaneReply", vp, 11, { mode: "acquired", index: 0, seq, spatialIndex }, reply);
    };
    complete(4, 0.5);
    expect(vp.mprShownSnap).toMatchObject({ seq: 4, acquired: { spatialIndex: 0.5 } });
    complete(6, 1.5);
    expect(vp.mprShownStamp).toEqual({ mode: 5, index: 1.5 });
    const newer = vp.mprShownSnap;
    complete(5, 1);
    complete(2);
    expect(vp.mprShownSnap).toBe(newer);
    expect(vp.mprShownStamp).toEqual({ mode: 5, index: 1.5 });
    complete(7);
    expect(vp.mprShownStamp).toEqual({ mode: 0, index: 0 });
    expect(vp.mprShownSnap).toMatchObject({ seq: 7 });
    const whole = vp.mprShownSnap;
    complete(6, 1.5);
    expect(vp.mprShownSnap).toBe(whole);
    expect(layout).toHaveBeenCalledTimes(3);
    expect(refuse).not.toHaveBeenCalled();
  });

  it("ignores an older slab success after newer fractional facts in the same generation", () => {
    const layout = vi.fn();
    const refuse = vi.fn();
    const p = page(["volumePlaneReply", "volumeSlabReply", "volumeModeWire", "volumeWindowFnName", "mprCell"], {
      activeCell: 0, volumeRefuseSentence: refuse, volumeLayout: layout,
      syncVolumeBar: vi.fn(), paintEdges: vi.fn(), paintOverlays: vi.fn(),
    });
    const vp = {
      cell: 1, mprMode: "acquired", mprGeneration: 11, mprResidency: 14, mprSendSeq: 8,
      mprShownStamp: { mode: 0, index: 0 }, mprShownSnap: { seq: 4 },
    };
    const reply = { ok: true, generation: 11, viewport: 1, residencyId: 14, width: 48 };
    const acquired = { spatialIndex: 0.5, origin: [11, 13, 5], slicePositionMm: 5 };
    p.call("volumePlaneReply", vp, 11, { mode: "acquired", index: 0, seq: 6, spatialIndex: 0.5 }, { ...reply, acquired });
    const held = vp.mprShownSnap;
    const slab = { mode: "acquired", index: 0, thickness: 5, slab: true };
    p.call("volumeSlabReply", vp, 11, { ...slab, seq: 5 }, { ...reply, sampleCount: 3 });
    expect(vp.mprShownStamp).toEqual({ mode: 5, index: 0.5 });
    expect(vp.mprShownSnap).toBe(held);
    expect(layout).toHaveBeenCalledTimes(1);

    // A newer slab is still accepted even while one more request is pending.
    p.call("volumeSlabReply", vp, 11, { ...slab, seq: 7 }, { ...reply, sampleCount: 3 });
    expect(vp.mprShownStamp).toEqual({ mode: 0, index: 0 });
    expect(vp.mprShownSnap).toMatchObject({ seq: 7, slab: true, facts: { sampleCount: 3 } });
    expect(layout).toHaveBeenCalledTimes(2);
    expect(refuse).not.toHaveBeenCalled();
  });

  it("publishes the physical facts only for the matching fractional draw", () => {
    const refuse = vi.fn();
    const restore = vi.fn();
    const p = page(["volumePlaneReply", "volumeModeWire", "volumeWindowFnName", "mprCell"], {
      activeCell: 0, volumeRefuseSentence: refuse, volumeRefusalRestore: restore,
      syncVolumeBar: vi.fn(), volumeLayout: vi.fn(), paintEdges: vi.fn(), paintOverlays: vi.fn(),
    });
    const vp = {
      cell: 1, mprMode: "acquired", mprGeneration: 11, mprResidency: 14, mprSendSeq: 3,
      mprPlaneDirty: false, mprShownStamp: { mode: 0, index: 0 },
      mprShownSnap: { mode: "acquired", index: 0 },
    };
    const drawn = { mode: "acquired", index: 0, seq: 3, spatialIndex: 0.5 };
    const actual = {
      ok: true, generation: 11, residencyId: 14, viewport: 1,
      acquired: { spatialIndex: 0.5, origin: [10, 20, 35], slicePositionMm: 35 },
    };
    for (const refused of [
      { ...actual, viewport: 2 },
      { ...actual, generation: 10 },
      { ...actual, acquired: { ...actual.acquired, spatialIndex: 0.25 } },
    ]) {
      p.call("volumePlaneReply", vp, 11, drawn, refused);
      expect(vp.mprShownStamp).toEqual({ mode: 0, index: 0 });
    }
    expect(restore).toHaveBeenCalledTimes(3);
    vp.mprPlaneDirty = true;
    p.call("volumePlaneReply", vp, 11, drawn, { ok: false, name: "fractional-plane" });
    expect(restore).toHaveBeenCalledTimes(3);
    p.call("volumePlaneReply", vp, 11, drawn, actual);
    expect(vp.mprShownStamp).toEqual({ mode: 5, index: 0.5 });
    expect(vp.mprShownSnap).toMatchObject({ index: 0, acquired: actual.acquired });
  });
});
