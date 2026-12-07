/* global sourceMode, remoteOwnerAt, displayedImage, remotePairs, remoteStillOwner */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { readFile } from "node:fs/promises";
import { observeImagesControl } from "./rendered-workflows.mjs";
import { observeServedAssets } from "./workflow-case-receipts.mjs";

export const headersReadInvocation = "metadata/default";
export const headersReadScript = "examples/folder-viewer/tests/browser/metadata.mjs";
export const headersReadScope = "headers-read-ui";
export const headersReadControl = "#headers";
export const headersReadCases = new Map([
  ["headers-local", { source: "local", case: "folder-held-headers-search" }],
  ["headers-remote", { source: "dicomweb", case: "dicomweb-retained-headers-search" }],
]);
export const headersReadPrefix = "F262_HEADERS_READ_CASE ";
const filterControl = "#filter";
const pair = ["(0008,1140)[0].(0008,1155)", "(0008,1140)[1].(0008,1155)"];
const nonce = /^[0-9a-f]{32}$/u;
const digest = /^[0-9a-f]{64}$/u;
const lease = /^(?:0|[1-9a-f][0-9a-f]{0,15})\.(?:0|[1-9a-f][0-9a-f]{0,15})$/u;
const triple = ["2.25.24990", "2.25.24991", "2.25.24992"];
const identityCounter = value => Number.isSafeInteger(value) && value >= 0;
const owned = value => Number.isSafeInteger(value) && value > 0;
const action = selector => ({ selector, visible: true, enabled: true });

export function verifyHeadersRead(source, witness) {
  const { owner, after, route, search } = witness;
  assert.deepEqual(Object.keys(witness).sort(), ["after", "owner", "route", "search"]);
  assert.deepEqual(after, owner, "the Headers search changed the displayed source owner");
  assert.deepEqual(search, {
    control: action(filterControl),
    first: { tags: pair, count: "1 of 2", current: 0 },
    next: [1, "2 of 2", true],
    previous: [0, "1 of 2", true],
    cleared: ["", 0],
  }, "the visible Headers search did not visit the two retained rows");
  if (source === "local") {
    assert.match(owner.held, lease);
    assert.deepEqual(owner, { source, cell: 0, file: "main.dcm", sop: "2.25.2491", frame: 0, held: owner.held });
    verifyLocalHeadersAttempts(owner, route);
  } else {
    assert.equal(source, "dicomweb");
    const { spawn, generation, decodeGeneration } = owner;
    assert(identityCounter(spawn), "the paired-worker spawn is not a nonnegative integer");
    assert(identityCounter(generation), "the display epoch is not a nonnegative integer");
    assert(owned(decodeGeneration) && decodeGeneration <= 0xffffffff, "the retained decode generation is not a nonzero u32");
    assert.deepEqual(owner, { source, cell: 1, identity: triple, spawn, generation, decodeGeneration });
    const [first, second] = route.opens;
    assert.equal(route.opens.length, 2);
    for (const open of [first, second]) {
      const { id, token } = open;
      assert([id, token].every(owned));
      assert.deepEqual(open, {
        id, token, matched: true, kind: "metadata", generation, decodeGeneration, identity: triple, parseCount: 1,
      }, "the metadata reply did not belong to the retained decode owner");
    }
    assert.notEqual(first.id, second.id);
    assert.notEqual(first.token, second.token);
    assert.deepEqual(route, { opens: [first, second], addedFetches: 0, addedLocalRequests: 0 });
  }
}

export function verifyLocalHeadersAttempts(owner, route) {
  const { previousOwner, attempts } = route;
  assert.deepEqual(Object.keys(route).sort(), ["attempts", "previousOwner"]);
  assert.match(previousOwner.held, lease);
  assert.deepEqual(previousOwner, { ...owner, held: previousOwner.held },
    "the Headers request followed a different displayed source");
  const expected = (held, status) => ({ path: "/headers", method: "POST", sameOrigin: true, status, held });
  if (previousOwner.held === owner.held) {
    assert.deepEqual(attempts, [expected(owner.held, 200)], "Headers did not use the current held file");
  } else {
    assert.deepEqual(attempts, [expected(previousOwner.held, 410), expected(owner.held, 200)],
      "Headers did not retire the stale lease and settle on the current held file");
  }
}

export async function observeLocalHeadersRequest(page, url, open) {
  const origin = new URL(url).origin;
  const responses = [];
  const onResponse = response => {
    const target = new URL(response.url());
    if (target.origin === origin && target.pathname === "/headers" && target.search === "" &&
      response.request().method() === "POST") responses.push(response);
  };
  page.on("response", onResponse);
  try {
    const sheet = await open();
    const attempts = await Promise.all(responses.map(async response => {
      const request = response.request();
      const target = new URL(response.url());
      return { path: target.pathname, method: request.method(), sameOrigin: target.origin === origin,
        status: response.status(), held: await request.headerValue("x-ocelli-file") };
    }));
    return { sheet, attempts };
  } finally {
    page.off("response", onResponse);
  }
}

export async function headersSourceOwner(page, source) {
  if (source === "local") {
    const displayed = await page.waitForFunction(() => {
      const vp = activeViewport(), image = displayedImage(vp);
      if (sourceMode !== "folder" || !image || vp.paintedImage !== image || remoteOwns(vp)) return null;
      const held = filePosts.get(image.file);
      if (!held) return null;
      return { source: "local", cell: vp.cell, file: image.file.name, sop: image.info.sopInstanceUid,
        frame: image.frame, held };
    }, null, { timeout: 15000 });
    try { return await displayed.jsonValue(); } finally { await displayed.dispose(); }
  }
  return page.evaluate(() => {
    const vp = activeViewport(), owner = remoteOwnerAt(vp);
    if (!owner || owner.vp !== vp || !vp.remoteDisplayed || owner.sourceKind !== 0) return null;
    const pair = remotePairs.get(owner.spawn);
    if (!remoteStillOwner(owner, pair) || pair.decodeGeneration !== owner.decodeGeneration) return null;
    const { studyUid, seriesUid, instanceUid } = owner.identity;
    return { source: "dicomweb", cell: vp.cell, identity: [studyUid, seriesUid, instanceUid], spawn: owner.spawn,
      generation: owner.epoch, decodeGeneration: owner.decodeGeneration };
  });
}

export function summarizeMetadataOpen(opened) {
  assert.equal(opened.sent.length, 1);
  const [request] = opened.sent;
  const fields = ["kind", "id", "requestToken", "generation", "decodeGeneration", "study", "series", "instance"];
  const matched = fields.every(key => request[key] === opened.reply?.[key]) &&
    opened.epoch === request.generation && opened.decode === request.decodeGeneration && opened.token === request.requestToken;
  return { id: request.id, token: request.requestToken, matched, kind: request.kind, generation: request.generation,
    decodeGeneration: request.decodeGeneration, identity: [request.study, request.series, request.instance],
    parseCount: opened.reply?.parseCount };
}

export async function createHeadersReadRun(binary, env = process.env) {
  const runId = env.OCELLI_WORKFLOW_RECEIPTS_RUN;
  if (!runId) return null;
  assert.match(runId, nonce);
  const assets = JSON.parse(await readFile(env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
  const observed = new Map();
  return {
    async start(source, url) {
      assert(!observed.has(source));
      const servedAssetsSha256 = await observeServedAssets(url, assets);
      return {
        reach: page => observeImagesControl(page, url, page, headersReadControl),
        filter: page => observeImagesControl(page, url, page, filterControl),
        async settle(control, witness) {
          assert(!observed.has(source));
          assert.deepEqual(control, action(headersReadControl));
          verifyHeadersRead(source, witness);
          assert.equal(await observeServedAssets(url, assets), servedAssetsSha256);
          observed.set(source, { control, witness, servedAssetsSha256 });
        },
      };
    },
    async finish(print) {
      assert.equal(observed.size, headersReadCases.size);
      const hash = createHash("sha256");
      for await (const chunk of createReadStream(binary)) hash.update(chunk);
      const binarySha256 = hash.digest("hex");
      for (const definition of headersReadCases.values()) {
        print(headersReadPrefix + JSON.stringify({ ...definition, ...observed.get(definition.source), runId, binarySha256 }));
      }
    },
  };
}

export function normalizeHeadersRead(stdout, { before, after, status, signal }) {
  assert.equal(status, 0);
  assert.equal(signal, null);
  assert.deepEqual(after, before);
  assert.equal(before.invocation, headersReadInvocation);
  assert.equal(before.script, headersReadScript);
  assert.match(before.tree, /^[0-9a-f]{40}$/u);
  assert.match(before.runId, nonce);
  for (const key of ["artifactDigest", "acquisitionDigest", "scriptSha256", "binarySha256", "servedAssetsSha256"]) {
    assert.match(before[key], digest);
  }
  const packets = stdout.split(/\r?\n/u).filter(line => line.startsWith(headersReadPrefix))
    .map(line => JSON.parse(line.slice(headersReadPrefix.length)));
  assert.equal(packets.length, headersReadCases.size);
  const viewerEvidence = [...headersReadCases].map(([workflow, definition]) => {
    const matches = packets.filter(row => row.case === definition.case);
    assert.equal(matches.length, 1);
    const [{ control, witness, ...binding }] = matches;
    assert.deepEqual(binding, { ...definition, runId: before.runId, binarySha256: before.binarySha256,
      servedAssetsSha256: before.servedAssetsSha256 });
    assert.deepEqual(control, action(headersReadControl));
    verifyHeadersRead(definition.source, witness);
    return { workflow, ...definition, invocation: headersReadInvocation, control: headersReadControl,
      tree: before.tree, artifactDigest: before.artifactDigest, exit: status, visible: true, enabled: true,
      settled: true, forced: false, outcome: "observed", providerScope: headersReadScope,
      runId: before.runId, routeWitness: witness };
  });
  return { binding: before, viewerEvidence, scopedObservations: [] };
}
