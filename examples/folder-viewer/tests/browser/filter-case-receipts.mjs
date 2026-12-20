import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeServedAssets } from "./workflow-case-receipts.mjs";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { viewerTool } from "./viewer-tool.mjs";
import { choosePicker } from "./select-picker.mjs";

export async function chooseFilterControl(page, id, value, keyboard = false) {
  const source = page.locator("#" + id);
  const trigger = source.locator("..").locator('button[role="combobox"]');
  await viewerTool(trigger);
  await trigger.waitFor({ state: "visible" });
  assert(await trigger.isEnabled(), await page.locator("#filter-note").textContent());
  if (!keyboard) return choosePicker(page, source, String(value));
  await trigger.press("Enter");
  const list = page.getByRole("listbox");
  await list.waitFor();
  await list.locator('[role="option"]:focus').waitFor();
  await page.keyboard.press("Home");
  const options = list.locator('[role="option"]');
  const focus = async i => page.waitForFunction(node => node === document.activeElement, await options.nth(i).elementHandle());
  await focus(0);
  const index = id === "image-filter" ? value : value / 25 - 1;
  for (let i = 0; i < index; i++) {
    await page.keyboard.press("ArrowDown");
    await focus(i + 1);
  }
  await page.keyboard.press("Enter");
  await list.waitFor({ state: "hidden" });
  assert.equal(await source.inputValue(), String(value));
}

const prefix = "F262_FILTER ";
const control = '[data-picker-for="image-filter"]';
export const filterCases = [
  { workflow: "filter-local", invocation: "window/default", case: "local-display-filters", source: "local",
    control, script: "examples/folder-viewer/tests/browser/window.mjs" },
  { workflow: "filter-dicomweb", invocation: "remote-display/default", case: "dicomweb-display-filters",
    source: "dicomweb", control, script: "examples/folder-viewer/tests/browser/remote-display.mjs" },
];

export async function observeFilter(page, url, source, binary) {
  const action = await observeImagesControl(page, url, page, control);
  const definition = filterCases.find(row => row.source === source);
  const runId = process.env.OCELLI_FILTER_RUN;
  const assets = runId && JSON.parse(await readFile(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
  const servedAssetsSha256 = runId && await observeServedAssets(url, assets);
  return async frames => {
    verifyFilterFrames(source, frames);
    if (!runId) return;
    assert.equal(binary, process.env.OCELLI_WORKFLOW_RECEIPTS_BINARY);
    assert.equal(await observeServedAssets(url, assets), servedAssetsSha256);
    const binarySha256 = createHash("sha256").update(await readFile(binary)).digest("hex");
    console.log(prefix + JSON.stringify({ ...definition, runId, binarySha256, servedAssetsSha256, action, frames }));
  };
}

export function verifyFilterFrames(source, frames) {
  assert(["local", "dicomweb"].includes(source));
  const expected = source === "local" ? [[160,0],[0,0],[80,0],[40,20],[100,10],
    [255,0],[208,0],[0,80],[80,40],[80,0]] : [87,0,44,64,44,87].map(v => Array(4).fill(v));
  assert.deepEqual(frames, expected.map(row => row.map(v => [v,v,v,255])));
}

export function normalizeFilters(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(before, after);
  const definition = filterCases.find(row => row.invocation === before.invocation);
  assert(definition && definition.script === before.script);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, /^[a-f0-9]{32}$/u);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], /^[a-f0-9]{64}$/u);
  }
  const lines = stdout.split(/\r?\n/u).filter(line => line.startsWith(prefix));
  assert.equal(lines.length, 1);
  const { frames, ...packet } = JSON.parse(lines[0].slice(prefix.length));
  const { runId, binarySha256, servedAssetsSha256, tree, artifactDigest } = before;
  assert.deepEqual(packet, { ...definition, runId, binarySha256, servedAssetsSha256,
    action: { selector: control, visible: true, enabled: true } });
  verifyFilterFrames(definition.source, frames);
  const row = { ...definition, tree, artifactDigest, exit: status, outcome: "observed", provider: "cpu",
    tier: "C", visible: true, enabled: true, settled: true, forced: false, routeWitness: { frames } };
  return { binding: before, viewerEvidence: [row], scopedObservations: [] };
}
