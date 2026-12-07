import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFile, realpath, writeFile } from "node:fs/promises";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = name => fileURLToPath(new URL(name, import.meta.url));
const hash = bytes => createHash("sha256").update(bytes).digest("hex");

export function normalizeStandingEvidence(capture, standing) {
  const viewerEvidence = [];
  const scopedObservations = [];
  for (const run of standing.namedCapture.runs) {
    assert.equal(run.status, "packets-bound", `named browser evidence is incomplete: ${run.invocation}`);
    const normalized = JSON.parse(execFileSync(process.execPath,
      [here("normalize-standing-named.mjs"), capture, run.invocation],
      { maxBuffer: 16 * 1024 * 1024 }));
    assert.deepEqual(normalized.binding, run.binding);
    viewerEvidence.push(...normalized.viewerEvidence);
    scopedObservations.push(...normalized.scopedObservations);
  }
  return { viewerEvidence, scopedObservations };
}

async function assembleProof([capturePath, output, ...extra]) {
  assert(capturePath && output && extra.length === 0,
    "usage: node assemble-workflow-proof.mjs CAPTURE PROOF");
  const capture = await realpath(capturePath);
  const commandsPath = join(capture, "standing-receipt.json");
  const commandsBytes = await readFile(commandsPath);
  const commandsReceipt = relative(dirname(output), commandsPath);
  const standing = JSON.parse(commandsBytes);
  assert.deepEqual(standing.aggregate.direct, { status: 0, signal: null }, "the browser capture did not complete");
  const beforeBytes = await readFile(join(capture, "product-before.json"));
  const afterBytes = await readFile(join(capture, "product-after.json"));
  assert.equal(hash(beforeBytes), standing.productProofs.beforeSha256);
  assert.equal(hash(afterBytes), standing.productProofs.afterSha256);
  const before = JSON.parse(beforeBytes);
  const after = JSON.parse(afterBytes);
  assert.deepEqual(before, after, "the viewer product changed during capture");

  const { viewerEvidence, scopedObservations } = normalizeStandingEvidence(capture, standing);

  const proof = {
    ...before.binding,
    profile: standing.profile ?? "portable",
    ...(standing.executionScope === "hosted-cpu" ? {
      executionScope: standing.executionScope,
      deviceCasesPending: standing.deviceCasesPending,
    } : {}),
    assets: before.assets,
    commandsReceipt,
    commandsReceiptSha256: hash(commandsBytes),
    viewerEvidence,
    scopedObservations,
    referenceEvidence: [],
  };
  await writeFile(output, JSON.stringify(proof, null, 2) + "\n", { flag: "wx" });
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await assembleProof(process.argv.slice(2));
}
