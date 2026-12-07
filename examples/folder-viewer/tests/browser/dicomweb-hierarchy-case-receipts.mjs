import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

export const hierarchyCase = Object.freeze({
  workflow: "dicomweb-browse-hierarchy", invocation: "dicomweb/default", case: "dicomweb-unfiltered-hierarchy",
  script: "examples/folder-viewer/tests/browser/dicomweb.mjs", source: "dicomweb",
  control: "#source-dicomweb", providerScope: "dicomweb-query-ui",
});

const study = "2.25.245001";
const series = "2.25.245002";
const instanceA = "2.25.245003";
const instanceB = "2.25.245004";
const steps = [
  { level: "study", state: "Choose a study.", action: "DICOMweb", parents: [null, null],
    upstream: "/dicom-web/studies", displayed: [study] },
  { level: "series", state: "Choose a series.", action: study, parents: [study, null],
    upstream: `/dicom-web/studies/${study}/series`, displayed: ["Back to studies", series] },
  { level: "instance", state: "Choose an instance.", action: series, parents: [study, series],
    upstream: `/dicom-web/studies/${study}/series/${series}/instances`, displayed: ["Back to studies", instanceA, instanceB] },
];
const hash = value => createHash("sha256").update(value).digest("hex");
const sha = /^[a-f0-9]{64}$/u;

export function verifyHierarchy(witness) {
  const { observations, initial, settled, browserRequests, upstreamGets } = witness;
  assert.deepEqual(upstreamGets, steps.map(step => step.upstream), "the upstream did not serve the exact hierarchy");
  assert.deepEqual(browserRequests, Array(3).fill("POST /dicweb/qido"), "browsing fetched or displayed an instance");
  assert.deepEqual(settled, initial, "browsing changed the held local view");
  assert.match(initial.pixels, sha);
  assert(Number.isSafeInteger(initial.canvases) && initial.canvases > 0);
  assert.equal(observations.length, steps.length);
  for (const [index, step] of steps.entries()) {
    assert.deepEqual(observations[index], {
      level: step.level, parents: step.parents, state: step.state,
      actionVisible: true, actionEnabled: true, status: 200,
      rows: step.displayed.map(label => ({ label, visible: true, enabled: true })),
    }, "a public hierarchy action, native parent scope or visible result did not settle");
  }
}

export async function createHierarchyObserver({ runId, binary, viewerUrl, assets, observeControl,
  readServed = observeServedAssets }) {
  assert.match(runId, /^[a-f0-9]{32}$/u);
  const servedAssetsSha256 = await readServed(viewerUrl, assets);
  const viewerOrigin = new URL(viewerUrl).origin;
  let action, witness;
  return {
    async browse(page, initial, readLocal, browserTrace, upstreamTrace) {
      action = await observeControl(page, viewerUrl, page, hierarchyCase.control);
      const browserStart = browserTrace.length, upstreamStart = upstreamTrace.length;
      const observations = [];
      for (const [index, step] of steps.entries()) {
        const trigger = index === 0 ? page.locator(hierarchyCase.control) :
          page.locator("#remote-list").getByRole("button", { name: step.action, exact: true });
        const actionVisible = await trigger.isVisible(), actionEnabled = await trigger.isEnabled();
        const [response] = await Promise.all([
          page.waitForResponse(candidate => {
            const address = new URL(candidate.url()), request = candidate.request();
            return address.origin === viewerOrigin && address.pathname === "/dicweb/qido" &&
              request.method() === "POST" && request.headers()["x-qido-level"] === step.level;
          }),
          trigger.click(),
        ]);
        const headers = response.request().headers();
        await page.waitForFunction(text => document.getElementById("remote-state")?.textContent === text, step.state);
        const rows = await page.locator("#remote-list button").all();
        observations.push({
          level: headers["x-qido-level"], actionVisible, actionEnabled,
          parents: [headers["x-qido-parent-study"] ?? null, headers["x-qido-parent-series"] ?? null],
          status: response.status(), state: await page.locator("#remote-state").textContent(),
          rows: await Promise.all(rows.map(async row => ({
            label: await row.textContent(), visible: await row.isVisible(), enabled: await row.isEnabled(),
          }))),
        });
      }
      witness = { observations, initial, settled: await readLocal(page),
        browserRequests: browserTrace.slice(browserStart).filter(value => value.includes("/dicweb/")),
        upstreamGets: upstreamTrace.slice(upstreamStart).filter(entry => entry.method === "GET")
          .map(entry => entry.path.split("?")[0]) };
      verifyHierarchy(witness);
    },
    async finish(print = console.log) {
      assert.deepEqual(action, { selector: hierarchyCase.control, visible: true, enabled: true });
      assert(witness, "the public DICOMweb hierarchy did not settle");
      assert.equal(await readServed(viewerUrl, assets), servedAssetsSha256);
      print(receiptPrefix + JSON.stringify({ invocation: hierarchyCase.invocation, name: hierarchyCase.case, runId,
        binarySha256: hash(await readFile(binary)), servedAssetsSha256, action, witness }));
    },
  };
}

export function normalizeHierarchy(stdout, { before, after, status, signal }) {
  assert.deepEqual([status, signal], [0, null]);
  assert.deepEqual(before, after);
  assert.deepEqual([before.invocation, before.script], [hierarchyCase.invocation, hierarchyCase.script]);
  assert.match(before.tree, /^[a-f0-9]{40}$/u);
  assert.match(before.runId, /^[a-f0-9]{32}$/u);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], sha);
  }
  const packets = stdout.split(/\r?\n/u).filter(line => line.startsWith(receiptPrefix));
  assert.equal(packets.length, 1);
  const packet = JSON.parse(packets[0].slice(receiptPrefix.length));
  for (const key of ["invocation", "runId", "binarySha256", "servedAssetsSha256"]) assert.equal(packet[key], before[key]);
  assert.equal(packet.name, hierarchyCase.case);
  assert(!Object.hasOwn(packet, "tier") && !Object.hasOwn(packet, "provider"));
  assert.deepEqual(packet.action, { selector: hierarchyCase.control, visible: true, enabled: true });
  verifyHierarchy(packet.witness);
  return { binding: before, viewerEvidence: [{
    ...hierarchyCase, tree: before.tree, artifactDigest: before.artifactDigest,
    exit: status, settled: true, visible: true, enabled: true, forced: false, outcome: "observed",
    routeWitness: packet.witness,
  }], scopedObservations: [] };
}
