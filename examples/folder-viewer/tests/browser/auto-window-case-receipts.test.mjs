import assert from "node:assert/strict";
import { test } from "node:test";
import { runInNewContext } from "node:vm";
import { observeAcceptedAutoPreview } from "./auto-window-native-preview.mjs";
import { verifyAutoWindowWitness, normalizeAutoWindow, autoWindowCases } from "./auto-window-case-receipts.mjs";

function fallback() {
  const corner = "WW 44.49993  WL 27.249973  Auto window, this image";
  return {
    shown: { series: "2.25.22721", sop: "2.25.22721.0", file: "big-00.dcm", index: 0, frame: 0, current: true,
      fault: "", held: "a.2", revision: 2, extent: [256, 256], nativeCanvas: true, corner,
      pixels: [[112, 112, 112, 255], [134, 134, 134, 255]] },
    native: { path: "POST /preview", status: 200, file: "a.1", frame: "0", responseFrame: "0", source: "held",
      owner: "big-00.dcm", currentPixels: true, explicitWindow: false, auto: "image", fn: "LINEAR_EXACT",
      mime: "application/octet-stream", extent: [256, 256, 1], length: 65536,
      window: ["44.49993", "27.249973"], pixels: [112, 134] },
    observation: { first: { line: corner }, replies: 3 }, cacheMiB: 1, failedSeriesWindows: 3,
  };
}

test("a per-image fallback binds the accepted native response even when the live lease changed", () => {
  assert.deepEqual(verifyAutoWindowWitness("fallback", fallback()), { tier: "C", provider: "cpu" });
  const withoutNative = fallback();
  delete withoutNative.native;
  assert.equal(verifyAutoWindowWitness("fallback", withoutNative).tier, undefined);
  for (const mutate of [
    item => { item.shown.index += 1; },
    item => { item.shown.sop = "2.25.22721.1"; },
    item => { item.shown.current = false; },
    item => { item.native.file = "invalid-lease"; },
    item => { item.native.owner = "another.dcm"; },
    item => { item.native.currentPixels = false; },
    item => { item.native.auto = "series"; },
    item => { item.native.explicitWindow = true; },
    item => { item.native.pixels[1] += 1; },
    item => { item.native.window[0] = ""; },
    item => { item.failedSeriesWindows = 0; },
    item => { item.shown.corner = item.shown.corner.replace(", this image", ""); },
  ]) {
    const item = fallback();
    mutate(item);
    assert.throws(() => verifyAutoWindowWitness("fallback", item));
  }
});

test("per-image fallback alone cannot stand in for the changed-file case", () => {
  const before = { invocation: "auto/default", script: "examples/folder-viewer/tests/browser/auto.mjs", tree: "a".repeat(40),
    runId: "b".repeat(32), artifactDigest: "c".repeat(64), binarySha256: "d".repeat(64),
    scriptSha256: "e".repeat(64), servedAssetsSha256: "f".repeat(64), acquisitionDigest: "0".repeat(64) };
  const payload = JSON.stringify({ name: autoWindowCases.fallback.case, payload: fallback() });
  assert.throws(() => normalizeAutoWindow("F262_WORKFLOW_CASE " + payload,
    { before, after: before, status: 0, signal: null }));
});

test("native body-backed pixels remain positive with an exact File", () => {
  const item = fallback();
  item.shown.held = "";
  item.native.source = "body";
  item.native.file = null;
  assert.deepEqual(verifyAutoWindowWitness("fallback", item), { tier: "C", provider: "cpu" });
  item.native.file = "a.1";
  assert.throws(() => verifyAutoWindowWitness("fallback", item));
});

test("the instrument joins the returned bytes to the File owner, never a different response", async () => {
  class SourceFile {
    constructor(name) { this.name = name; }
  }
  class ObservedResponse {
    constructor(headers, status, byte) {
      this.status = status;
      this.ok = status === 200;
      this.headers = new Headers(headers);
      this.byte = byte;
    }
    async arrayBuffer() { return Uint8Array.of(this.byte).buffer; }
  }
  const file = new SourceFile("big-00.dcm"), wrong = new SourceFile("big-01.dcm");
  const queued = [];
  const window = { location: { href: "http://127.0.0.1/", origin: "http://127.0.0.1" }, fetch: async () => queued.shift() };
  runInNewContext(`(${observeAcceptedAutoPreview.toString()})();`, { window, Response: ObservedResponse, URL, File: SourceFile, Headers });
  const post = async (path, init, response) => {
    queued.push(response);
    return window.fetch(path, { method: "POST", ...init });
  };
  await post("/file", { body: file }, new ObservedResponse({ "X-Ocelli-File": "a.1" }, 200, 0));
  const fromLease = await post("/preview", { headers: { "X-Ocelli-File": "a.1", "X-Ocelli-Frame": "0" } },
    new ObservedResponse({ "X-Ocelli-Auto-Window": "image" }, 200, 1));
  const accepted = { bytes: new Uint8Array(await fromLease.arrayBuffer()) };
  await post("/file", { body: file }, new ObservedResponse({ "X-Ocelli-File": "a.2" }, 200, 0));
  assert.equal(window.__autoAcceptedPreview({ file }, accepted, 256).file, "a.1");
  assert.equal(window.__autoAcceptedPreview({ file: wrong }, accepted, 256), null);
  assert.equal(window.__autoAcceptedPreview({ file }, { bytes: accepted.bytes.slice() }, 256), null);
  const fromBody = await post("/preview", { body: file }, new ObservedResponse({}, 200, 2));
  const body = { bytes: new Uint8Array(await fromBody.arrayBuffer()) };
  assert.equal(window.__autoAcceptedPreview({ file }, body, 256).source, "body");
  assert.equal(window.__autoAcceptedPreview({ file: wrong }, body, 256), null);
  const sameOriginWrongRoute = await post("/measure", { body: file }, new ObservedResponse({}, 200, 3));
  assert.equal(window.__autoAcceptedPreview({ file }, { bytes: new Uint8Array(await sameOriginWrongRoute.arrayBuffer()) }, 256), null);
});
