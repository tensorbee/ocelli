import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createReadStream, readFileSync } from "node:fs";
import { isDeepStrictEqual } from "node:util";
import { observeServedAssets, receiptPrefix } from "./workflow-case-receipts.mjs";

const digest = /^[0-9a-f]{64}$/;
const script = "examples/folder-viewer/tests/browser/documents.mjs";
const originalDocumentsScript = "e63c554eef553dcb9b302338013899023fdffb9c576c92c6620a2d3d4bc0c2da";
const sourceIdentity = createHash("sha256").update(JSON.stringify([
  "2.25.25800", "1.2.840.10008.5.1.4.1.1.2", "2.25.25800.1.1",
])).digest("hex");
const documentClasses = ["1.2.840.10008.5.1.4.1.1.88.34", "1.2.840.10008.5.1.4.1.1.88.59"];
const documentSaveControl = { selector: "#save-marks", visible: true, enabled: true };
const provider = { A: "webgpu", B: "webgl2", C: "cpu" };
const remoteVolumeInvocation = "documents/remote-volume-capture";
const remoteVolumeName = "dicomweb-volume-axial-ray-dicom";
const webglOverride = "[gpucount] WebGPU disabled for the explicit WebGL2 observation";
const cases = {
  "documents/default": [
    ["local-mono-and-rgb-exact-capture", "capture-local-stack", "#capture-rendered", "local"],
    ["local-sr-kos-save-reopen", "documents-workflow", "#load-marks", "local"],
  ],
  "documents/gsps-browser": [
    ["gsps-local-apply-capture-clear", "gsps-apply-scoped", "#load-marks", "local"],
    ["gsps-local-export-reapply", "gsps-export-scoped", "#export-gsps", "local"],
  ],
  "documents/remote-capture": [["remote-stack-exact-capture", "capture-remote-stack", "#capture-rendered", "dicomweb"]],
  "documents/volume-capture": [["local-volume-exact-capture", "capture-volume", "#capture-rendered", "local"]],
  [remoteVolumeInvocation]: [[remoteVolumeName, "capture-volume", "#capture-rendered", "dicomweb"]],
};

export function isDocumentsCase(workflow, invocation, name, source) {
  return workflow === "documents-workflow" && invocation === "documents/default" &&
    name === "local-sr-kos-save-reopen" && source === "local";
}

export function isDocumentsWitness(witness) {
  const files = witness?.documents;
  if (!Array.isArray(files) || files.length !== 2 ||
      !files.every(file => typeof file?.sha256 === "string" && digest.test(file.sha256)) ||
      files[0].sha256 === files[1].sha256) return false;
  return isDeepStrictEqual(witness, {
    route: "local-document-reopen",
    sourceBefore: { identity: sourceIdentity, frameIndex: 0 },
    sourceAfter: { identity: sourceIdentity, frameIndex: 0 },
    saveControl: documentSaveControl,
    documents: documentClasses.map((sopClass, index) => ({
      sopClass, sha256: files[index].sha256, source: sourceIdentity,
    })),
    reopened: files.map(file => file.sha256),
    before: { marks: 0, keys: 0 },
    after: { marks: 1, keys: 1 },
  });
}

async function fileDigest(path) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  return hash.digest("hex");
}

export function createDocumentsObserver(runId, invocation, binary, observeControl, assetManifest) {
  assert.match(runId, /^[0-9a-f]{32}$/);
  assert.ok(Object.hasOwn(cases, invocation));
  const controls = new Map(), facts = new Map();
  let url, servedAssetsSha256, saveControl;
  return {
    async bind(viewerUrl) {
      assert(!url, "the case already owns a release server");
      url = viewerUrl;
      servedAssetsSha256 = await observeServedAssets(url, assetManifest);
    },
    async verify() {
      assert.equal(await observeServedAssets(url, assetManifest), servedAssetsSha256);
    },
    verifyVolumeWorker(source) {
      assert.equal(createHash("sha256").update(source).digest("hex"), assetManifest["/volume-worker.js"],
        "the remote volume provider probe did not use the sealed production worker");
    },
    async reach(page, name) {
      const definition = cases[invocation].find(([key]) => key === name);
      assert(definition && !controls.has(name) && url, "unknown or duplicate owning action");
      controls.set(name, await observeControl(page, url, page, definition[2]));
    },
    async reachDocumentSave(page) {
      assert(invocation === "documents/default" && url && !saveControl, "unknown or duplicate Save marks action");
      saveControl = await observeControl(page, url, page, documentSaveControl.selector);
    },
    settle(name, witness) {
      assert(controls.has(name) && !facts.has(name), "the action did not reach the visible control");
      if (name === "local-sr-kos-save-reopen") {
        witness = { ...witness, saveControl };
        assert(isDocumentsWitness(witness), "SR/KOS did not settle both public actions and the held fixture source");
      }
      if (invocation === remoteVolumeInvocation) verifyRemoteVolumeCapture(witness, witness.tier);
      facts.set(name, witness);
    },
    async finish(print = console.log) {
      assert.equal(facts.size, cases[invocation].length, "the invocation did not settle its declared cases");
      const binarySha256 = await fileDigest(binary);
      const pythonSha256 = await fileDigest(process.env.OCELLI_PYTHON);
      for (const [name, witness] of facts) {
        print(receiptPrefix + JSON.stringify({
          runId, invocation, name, binarySha256, pythonSha256, servedAssetsSha256, control: controls.get(name), witness,
        }));
      }
    },
  };
}

export function verifyRemoteVolumeCapture(witness, requestedTier) {
  assert.ok(["A", "B"].includes(requestedTier) && witness?.tier === requestedTier,
    "remote volume capture requires an exact observed GPU tier");
  const { captures, devices } = witness;
  assert.ok(Array.isArray(devices));
  const webgpu = devices.some(line => /^\[gpucount\] device ok ocelli device$/u.test(line));
  const override = devices.indexOf(webglOverride);
  if (requestedTier === "A") {
    assert(webgpu && override === -1, "ordinary remote volume needs its actual WebGPU device and no backend override");
  } else {
    assert(!webgpu && override >= 0 && devices.slice(override + 1).some(line =>
      /^\[gpucount\] WebGL2 .+/u.test(line) && !/swiftshader|llvmpipe|software/iu.test(line)),
    "supplemental WebGL2 needs an observed override before a physical WebGL2 device");
  }
  assert.equal(captures.length, 3);
  const positive = value => Number.isSafeInteger(value) && value > 0;
  const study = "2.25.25500", seriesUid = "2.25.25501";
  const nativeRefs = Array.from({ length: 8 }, (_, index) =>
    ["1.2.840.10008.5.1.4.1.1.2", seriesUid + "." + (index + 1)]);
  const { owner: initialOwner } = captures[0];
  for (const [index, { owner, binding, reply, download }] of captures.entries()) {
    const { viewport, generation, series, residency, revision } = owner;
    assert.equal(viewport, 0);
    assert.ok([generation, series, residency, revision].every(positive));
    assert.deepEqual([generation, series, residency], [initialOwner.generation, initialOwner.series, initialOwner.residency]);
    assert.deepEqual(owner.remote, [study, seriesUid, seriesUid + ".1"]);
    assert.equal(owner.mode, index === 0 ? "axial" : "ray");
    assert.equal(owner.gpu, 1);
    assert.deepEqual(binding, { viewport, generation, series, residency, tier: requestedTier });
    assert.equal(reply.ok, true);
    assert.ok([reply.id, reply.publication].every(positive));
    assert.deepEqual([reply.viewport, reply.generation, reply.residency, reply.revision],
      [viewport, generation, residency, revision]);
    assert.deepEqual(reply.keys, ["blob", "generation", "height", "id", "kind", "name", "ok", "publication",
      "residencyId", "revision", "viewport", "width"]);
    assert.equal(reply.type, "application/dicom");
    assert.equal(download.format, "DICM");
    assert.equal(download.sopClass, "1.2.840.10008.5.1.4.1.1.7");
    assert.equal(download.study, study);
    assert.deepEqual(download.sources, nativeRefs);
    assert.deepEqual(download.extent, reply.extent);
    assert.ok(download.extent.length === 2 && download.extent.every(positive));
    const [width, height] = download.extent;
    assert.ok([width * height, width * height * 3].includes(download.sampleCount));
    assert.match(download.fileSha256, digest);
    assert.match(download.visiblePixels, digest);
    assert.equal(download.encodedPixels, download.visiblePixels);
    if (index > 0) {
      assert.ok(reply.id > captures[index - 1].reply.id && reply.publication > captures[index - 1].reply.publication,
        "a new mode or camera publication must own the next capture");
    }
  }
  assert.notEqual(captures[1].download.visiblePixels, captures[2].download.visiblePixels);
  assert.equal(new Set(captures.map(frame => frame.download.fileSha256)).size, 3);
  return requestedTier;
}

function qualifyProvider(workflow, witness, requestedTier) {
  if (workflow === "capture-volume") {
    assert(["A", "B", "C"].includes(requestedTier) && witness?.tier === requestedTier &&
      witness.source === "local" && witness.mode === "axial" &&
      witness.admittedGpu === (requestedTier === "C" ? 0 : 1), "named volume provider and held plane disagree");
    return requestedTier;
  }
  if (workflow === "capture-remote-stack") {
    assert(Number.isInteger(witness?.renderers) && witness.renderers > 0 && witness.adapterAttempts === 0 &&
      witness.webglAttempts === 0 && Number.isSafeInteger(witness.revision) && witness.revision > 0,
    "remote capture lacks matching physical CPU publication");
    return "C";
  }
  if (workflow === "gsps-export-scoped") {
    assert.deepEqual(witness, {
      route: "local-gsps-export-reapply", sopClass: "1.2.840.10008.5.1.4.1.1.11.1",
      corners: [[1, 1], [4, 3]], window: [104, 16, "LINEAR"], polarity: "IDENTITY",
      matchingRaster: true, refusedGeometry: true, ignoredStaleReply: true, refusedInexactInvert: true,
    });
    return "C";
  }
  const route = workflow === "gsps-apply-scoped" ? "local-gsps-canvas-2d" : "local-stack-canvas-2d";
  assert.deepEqual(witness, { route });
  return "C";
}

function verifyRemoteVolumeStanding(before, standing) {
  for (const key of ["tree", "artifactDigest", "binarySha256", "servedAssetsSha256",
    "script", "scriptSha256", "invocation"]) {
    assert.equal(standing[key], before[key], `remote volume standing identity changed: ${key}`);
  }
  assert.deepEqual(standing.args, ["--remote-volume-capture"]);
  assert.equal(standing.tier, "A");
  assert.deepEqual(standing.direct, { status: 0, signal: null });
  assert.match(standing.logSha256, digest);
}

export function normalizeDocuments(stdout, { before, after, status, signal, remoteVolumeStanding }) {
  assert.equal(status, 0, "the browser invocation did not pass directly");
  assert.equal(signal, null, "the browser invocation was interrupted");
  assert.deepEqual(before, after, "source or artifact binding changed");
  assert.match(before.tree, /^[0-9a-f]{40}$/);
  assert.match(before.runId, /^[0-9a-f]{32}$/);
  assert.equal(before.script, script);
  const slots = cases[before.invocation];
  assert.ok(slots, "unregistered Documents invocation");
  for (const key of ["binarySha256", "artifactDigest", "servedAssetsSha256", "scriptSha256", "pythonSha256"]) {
    assert.match(before[key], digest);
  }
  const raw = stdout.split(/\r?\n/).filter(line => line.startsWith(receiptPrefix))
    .map(line => JSON.parse(line.slice(receiptPrefix.length)));
  assert.equal(raw.length, slots.length, "the invocation omitted a named Documents case");
  const viewerEvidence = [], scopedObservations = [];
  for (const [name, workflow, control, source] of slots) {
    const matches = raw.filter(record => record.name === name);
    assert.equal(matches.length, 1, "duplicate or missing Documents case");
    const record = matches[0];
    for (const key of ["runId", "binarySha256", "pythonSha256", "servedAssetsSha256", "invocation"]) {
      assert.equal(record[key], before[key], "Documents ran from a different binding");
    }
    assert.deepEqual(record.control, { selector: control, visible: true, enabled: true });

    const row = { workflow, invocation: before.invocation, case: name, source, control,
      tree: before.tree, artifactDigest: before.artifactDigest, exit: status,
      settled: true, enabled: true, visible: true, forced: false, outcome: "observed" };
    if (before.invocation === remoteVolumeInvocation) {
      const tier = verifyRemoteVolumeCapture(record.witness, before.tier);
      const observed = { ...row, tier, provider: provider[tier], routeWitness: record.witness };
      if (tier === "A" && remoteVolumeStanding !== undefined) {
        verifyRemoteVolumeStanding(before, remoteVolumeStanding);
        viewerEvidence.push(observed);
      } else if (tier === "B") {
        scopedObservations.push({ ...observed, backendOverride: "webgpu-disabled-in-volume-worker",
          reason: "The selected WebGL2 observation used the explicit backend override." });
      } else {
        scopedObservations.push({ ...observed, reason: "The observation lacks a matching sealed Tier A standing registration." });
      }
    } else if (isDocumentsCase(workflow, before.invocation, name, source)) {
      assert.equal(before.tier, undefined, "document interchange cannot gain a raster tier");
      if (before.scriptSha256 === originalDocumentsScript &&
          isDeepStrictEqual(record.witness, { route: "local-document-reopen" })) {
        scopedObservations.push({ ...row, provider: null });
      } else {
        assert(isDocumentsWitness(record.witness), "SR/KOS lacks public Save, exact source or fresh reopen evidence");
        viewerEvidence.push({ ...row, providerScope: "documents-ui", routeWitness: record.witness });
      }
    } else {
      const tier = qualifyProvider(workflow, record.witness, before.tier);
      viewerEvidence.push({ ...row, tier, provider: provider[tier] });
    }
  }
  return { binding: { ...before }, viewerEvidence, scopedObservations };
}

export function assetsFromEnvironment() {
  const manifest = JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
  assert.match(manifest["/lib/rendered-capture.js"], digest);
  return manifest;
}
