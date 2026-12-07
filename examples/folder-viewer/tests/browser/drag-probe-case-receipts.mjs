/* global displayedImage, noteKey, sourceMode */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const invocation = "marks-tools/default";
const control = "#tool-dragprobe";
const proofCase = "folder-drag-probe-visible-native-values";
const script = "examples/folder-viewer/tests/browser/marks-tools.mjs";
export const dragProbeCase = {
  workflow: "roi-drag-probe", providerScope: "native-value-ui", case: proofCase, invocation, script, control, source: "local",
};
const targets = [[30, 18, 40], [35, 30, 200]];
const hash = data => createHash("sha256").update(data).digest("hex");

export function verifyDragProbe(witness) {
  assert.deepEqual(witness.control, { selector: control, visible: true, enabled: true });
  const { before, after, samples } = witness;
  assert.deepEqual(after, before, "the released probe changed its image or kept a mark");
  assert.deepEqual([before.source, before.name, before.sop, before.series, before.frame, before.extent],
    ["folder", "etdrs-l.dcm", "2.25.283010", "2.25.283020", 0, [64, 48]]);
  assert(Number.isSafeInteger(before.load) && before.load > 0 && typeof before.file === "string" && before.file.length > 0);
  assert(before.visible && before.current && !before.readout && before.marks === 0 && before.ink === 0);
  assert.equal(samples.length, targets.length);
  for (const [at, [column, row, value]] of targets.entries()) {
    const { owner, readout, native } = samples[at];
    assert.deepEqual(owner, { ...before, readout: true }, "the probe did not read its current Folder image");
    assert.deepEqual([native.file, native.frame, native.status, native.replyFrame], [before.file, "0", 200, 0]);
    assert(native.points.length === 2 && native.points.every(Number.isFinite));
    assert.deepEqual(native.points.map(Math.floor), [column, row]);
    const { point, unit } = native;
    assert.equal(typeof unit, "string");
    assert(unit.length > 0);
    assert.deepEqual(point, { column: column + 1, row: row + 1, index_column: column, index_row: row,
      padding: false, value, text: `${value} ${unit}` });
    assert.equal(readout, `C ${column + 1}  R ${row + 1}  ${point.text}`);
  }
}

async function observeOwner(page) {
  return page.evaluate(() => {
    const vp = activeViewport(), image = displayedImage(vp), canvas = vp.dom.canvas;
    return {
      source: sourceMode, name: image.file.name, sop: image.info.sopInstanceUid, series: image.info.seriesUid,
      file: filePosts.get(image.file), frame: image.frame, load: vp.loadToken, extent: [canvas.width, canvas.height],
      current: vp.paintedImage === image && !vp.tileMode && !remoteOwns(vp) && !vp.mprMode,
      visible: canvas.checkVisibility(), readout: document.getElementById("cross-read").checkVisibility(),
      marks: (notes.get(noteKey(image)) ?? []).length, ink: vp.dom.ink.querySelectorAll("g[data-id]").length,
    };
  });
}

export async function observeFolderDragProbe({ page, url, client }) {
  const reached = await observeImagesControl(page, url, page, control);
  await page.locator(control).click();
  const before = await observeOwner(page);
  const samples = [];
  const start = await client(page, 27.5, 18.5);
  await page.mouse.move(...start);
  await page.mouse.down();
  for (const [column, row, value] of targets) {
    const reply = page.waitForResponse(response => {
      const request = response.request();
      const address = new URL(response.url());
      const headers = request.headers();
      return address.origin === new URL(url).origin && address.pathname === "/value" && request.method() === "POST" &&
        headers["x-ocelli-file"] === before.file && headers["x-ocelli-frame"] === "0" &&
        headers["x-ocelli-points"]?.split(",").map(Number).map(Math.floor).join(",") === `${column},${row}`;
    });
    await page.mouse.move(...await client(page, column + 0.5, row + 0.5));
    const response = await reply;
    const { unit, frame: replyFrame, points: nativePoints } = await response.json();
    const readout = `C ${column + 1}  R ${row + 1}  ${value} ${unit}`;
    const label = page.locator("#cross-read");
    await page.waitForFunction(text => document.getElementById("cross-read").textContent === text, readout);
    const headers = response.request().headers();
    assert.equal(nativePoints.length, 1);
    samples.push({ owner: await observeOwner(page), readout: await label.textContent(),
      native: { file: headers["x-ocelli-file"], frame: headers["x-ocelli-frame"], status: response.status(),
        replyFrame, points: headers["x-ocelli-points"].split(",").map(Number), point: nativePoints[0], unit } });
  }
  await page.mouse.up();
  await page.mouse.move(...await client(page, 36.5, 30.5));
  await page.locator("#cross-read").waitFor({ state: "hidden" });
  const witness = { control: reached, before, samples, after: await observeOwner(page) };
  verifyDragProbe(witness);
  return witness;
}

export async function folderDragProbePacket({ witness, binary, url, runId }) {
  const assets = JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
  return receiptPrefix + JSON.stringify({ witness, runId, case: proofCase,
    binarySha256: hash(await readFile(binary)), servedAssetsSha256: await observeServedAssets(url, assets) });
}

export function normalizeDragProbe(raw, { before, after, status, signal }) {
  assert.deepEqual([status, signal, after], [0, null, before]);
  assert.deepEqual([before.invocation, before.script], [invocation, script]);
  assert.match(before.runId, /^[a-f0-9]{32}$/u);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  for (const field of ["artifactDigest", "binarySha256", "servedAssetsSha256", "scriptSha256", "acquisitionDigest"]) {
    assert.match(before[field], /^[a-f0-9]{64}$/u);
  }
  const packets = raw.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length))).filter(packet => packet.case === proofCase);
  assert.equal(packets.length, 1);
  const [{ witness, runId, binarySha256, servedAssetsSha256 }] = packets;
  assert.deepEqual([runId, binarySha256, servedAssetsSha256], [before.runId, before.binarySha256, before.servedAssetsSha256]);
  verifyDragProbe(witness);
  return { binding: before, viewerEvidence: [], scopedObservations: [{
    tree: before.tree, artifactDigest: before.artifactDigest, control, case: proofCase, invocation, source: "local",
    workflow: "roi-drag-probe", providerScope: "native-value-ui", outcome: "observed", exit: 0, settled: true,
    enabled: true, visible: true, forced: false, routeWitness: witness,
  }] };
}
