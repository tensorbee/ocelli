import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { lstat, readFile, realpath } from "node:fs/promises";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const schema = "f262-standing-named-capture-v1";
const browser = "examples/folder-viewer/tests/browser";
const recipes = JSON.parse(await readFile(new URL("./workflow-recipes.json", import.meta.url)));
const sha = bytes => createHash("sha256").update(bytes).digest("hex");
const hashJson = value => sha(JSON.stringify(value));
const success = { status: 0, signal: null };
const nonce = /^[0-9a-f]{32}$/u;
const digest = /^[0-9a-f]{64}$/u;
const [directory, invocation] = process.argv.slice(2);
assert(directory && Object.hasOwn(recipes, invocation) && process.argv.length === 4,
  "usage: node normalize-standing-named.mjs CAPTURE INVOCATION");
const recipe = recipes[invocation];
const prefixes = Object.keys(recipe.prefixes);
const out = await realpath(directory);
const bytes = name => readFile(join(out, name));
const json = async name => JSON.parse(await bytes(name));
async function sidecar(descriptor, name) {
  assert.deepEqual(Object.keys(descriptor).sort(), ["path", "sha256"]);
  assert.equal(descriptor.path, name);
  assert.match(descriptor.sha256, digest);
  assert((await lstat(join(out, name))).isFile(), "sidecar must be a receipt-local regular file");
  const value = await bytes(name);
  assert.equal(sha(value), descriptor.sha256, "named evidence sidecar bytes changed");
  return value;
}

const receipt = await json("standing-receipt.json");
assert.deepEqual(receipt.aggregate.direct, success, "a failing standing replay cannot qualify a named case");
await sidecar({ path: receipt.aggregate.log, sha256: receipt.aggregate.sha256 }, "gate.log");
assert(receipt.runs.every(run => run.status === "completed" &&
  run.direct.status === 0 && run.direct.signal === null), "standing registration did not pass directly");
const registrationBytes = await bytes("registration.json");
assert.equal(sha(registrationBytes), receipt.registrationSha256);
const plan = JSON.parse(registrationBytes);
assert.equal(plan.tree, receipt.tree);
assert.equal(plan.profile ?? "portable", receipt.profile ?? "portable");
assert.deepEqual(receipt.runs.map(run => run.invocation), plan.commands.map(row => row.invocation));
assert.equal(receipt.namedCapture.schema, schema);
assert.deepEqual(receipt.namedCapture.runs.map(run => run.invocation), plan.namedCapture.invocations);
assert.equal(new Set(plan.namedCapture.invocations).size, plan.namedCapture.invocations.length);
const index = plan.commands.findIndex(row => row.invocation === invocation);
assert(index >= 0);
const prefix = String(index + 1).padStart(2, "0");
const [named] = receipt.namedCapture.runs.filter(row => row.invocation === invocation);
assert.equal(named.status, "packets-bound", "direct registration has no complete named packets");
const { binding, acquisition } = named;
assert.equal(acquisition.schema, schema);
assert.equal(acquisition.harnessTree, receipt.tree);
assert.equal(acquisition.registrationSha256, receipt.registrationSha256);
assert.equal(binding.acquisitionDigest, hashJson(acquisition));
assert.match(acquisition.runId, nonce);
assert.match(receipt.tree, /^[0-9a-f]{40}$/u);
const currentGit = args => execFileSync("git", ["--no-optional-locks", ...args], { cwd: plan.repo });
currentGit(["diff", "--cached", "--quiet", receipt.tree, "--"]);
currentGit(["diff", "--quiet", "--"]);
const checker = join(plan.repo, browser, "workflow-commands.py");
assert.equal(sha(await readFile(checker)), plan.checkerSha256);
assert.equal(sha(await readFile(join(plan.repo, "bin/ocelli.sh"))), plan.gateSha256);
const options = [];
if (receipt.profile !== undefined && receipt.profile !== "portable") options.push("--profile", receipt.profile);
if (receipt.executionScope === "hosted-cpu") {
  assert.equal(plan.executionScope, "hosted-cpu");
  assert.deepEqual(plan.deviceCasesPending, receipt.deviceCasesPending);
  options.push("--hosted-cpu");
}
execFileSync(process.env.OCELLI_PYTHON || "python3", ["-B", checker, plan.repo,
  "--receipt", join(out, "standing-receipt.json"), "--tree", receipt.tree, ...options]);
const row = plan.commands[index];
assert.equal(row.script, `${browser}/${invocation.split("/")[0]}.mjs`);
assert.equal(row.kind, "browser-candidate");
assert.equal(sha(await readFile(join(plan.repo, row.script))), plan.scriptSha256[invocation]);
const started = JSON.parse(await sidecar(acquisition.startedReceipt, prefix + ".started.json"));
assert.equal(started.invocation, invocation);
function resolved(value) {
  switch (value) {
    case "$viewer_browser_binary": return started.resolved.binary;
    case "$viewer_browser_python": return started.resolved.python;
    case "$fusion_browser_tier": return started.resolved.fusion;
    case "${OCELLI_F258_TIER:-C}": {
      const tier = started.environment.OCELLI_F258_TIER;
      assert(["A", "B", "C"].includes(tier));
      return tier;
    }
    default:
      assert(!value.includes("$"), "unbound standing argument");
      return value;
  }
}
assert.deepEqual(acquisition.argv, [row.script, ...row.args.map(resolved)]);
assert.deepEqual(started.argv, acquisition.argv);
assert.deepEqual(started.environment, Object.fromEntries(Object.entries(row.env).map(([name, value]) =>
  [name, resolved(value)])));
if (started.resolved.binary) assert.equal(await realpath(started.resolved.binary), plan.viewer);
const variableValues = {
  run: acquisition.runId, binary: plan.viewer, enabled: "1", "mpeg2-fixtures": plan.mpeg2Fixtures,
  "waveform-hash": plan.productBefore.waveformAssets["/lib/ocelli-core/waveform.js"],
  "waveform-assets": join(out, "waveform-assets.json"), "mpeg2-assets": join(out, "mpeg2-assets.json"),
  "mpeg2-authority": plan.mpeg2Authority?.mode,
  "mpeg2-authority-manifest": join(out, "mpeg2-fixture-authority"),
  "mpeg2-authority-hash": plan.mpeg2Authority?.sha256,
  "mpeg2-authority-profile": plan.mpeg2Authority?.profile,
};
const hostedScope = receipt.executionScope === "hosted-cpu" ? {
  "mpr/default": "OCELLI_F262_HOSTED_MPR_CPU",
  "priors/default": "OCELLI_F262_HOSTED_PRIORS_CPU",
  "slab/default": "OCELLI_F262_HOSTED_SLAB_CPU",
  "volume-ray/default": "OCELLI_F262_HOSTED_RAY_CPU",
}[invocation] : undefined;
assert.deepEqual(started.namedBindings, {
  OCELLI_WORKFLOW_RECEIPTS_RUN: acquisition.runId,
  OCELLI_WORKFLOW_RECEIPTS_BINARY: plan.viewer,
  OCELLI_WORKFLOW_RECEIPTS_ASSETS: join(out, "asset-expectations.json"),
  ...Object.fromEntries(Object.entries(recipe.bindings).map(([name, value]) => [name, variableValues[value]])),
  ...(hostedScope ? { [hostedScope]: "1" } : {}),
});
const direct = JSON.parse(await sidecar(acquisition.directReceipt, prefix + ".direct.json"));
assert.equal(direct.invocation, invocation);
assert.deepEqual(direct.direct, success);
assert.deepEqual(receipt.runs[index].direct, success);
assert.deepEqual(acquisition.directLog, { path: direct.log, sha256: direct.sha256 });
assert.equal(receipt.runs[index].log, direct.log);
assert.equal(receipt.runs[index].sha256, direct.sha256);
const full = await sidecar(acquisition.directLog, prefix + ".log");
const raw = await sidecar(acquisition.rawPackets, prefix + ".named.raw.log");
const prefixLines = full.toString("utf8").match(/[^\n]*(?:\n|$)/gu).filter(line =>
  prefixes.some(start => line.startsWith(start)));
assert.deepEqual(raw, Buffer.from(prefixLines.join("")), "raw packets must be the exact direct-output slice");
for (const [packetPrefix, expected] of Object.entries(recipe.prefixes)) {
  const count = prefixLines.filter(line => line.startsWith(packetPrefix)).length;
  assert(count > 0 && (expected === null || count === expected),
    `${invocation}: wrong number of ${packetPrefix.trim()} packets in the sealed direct output`);
}
assert.deepEqual(acquisition.assetManifest, plan.namedCapture.assetManifest);
const assets = JSON.parse(await sidecar(acquisition.assetManifest, "asset-expectations.json"));
const proof = plan.productBefore;
const identity = { schema: "f262-named-product-v1", tree: receipt.tree,
  binarySha256: sha(await readFile(plan.viewer)), servedAssetsSha256: hashJson(Object.entries(assets)) };
assert.deepEqual(assets, proof.assets);
assert.deepEqual(identity, proof.productIdentity);
assert.equal(receipt.artifactDigest, hashJson(identity));
for (const stage of ["before", "after"]) {
  const object = JSON.parse(await sidecar({ path: `product-${stage}.json`,
    sha256: receipt.productProofs[`${stage}Sha256`] }, `product-${stage}.json`));
  assert.deepEqual(object.assets, assets);
  assert.deepEqual(object.productIdentity, identity);
  assert.equal(object.binding.artifactDigest, receipt.artifactDigest);
}
assert.deepEqual(JSON.parse(await sidecar(acquisition.postBinding, prefix + ".named.post.json")), {
  runId: acquisition.runId, scriptSha256: plan.scriptSha256[invocation],
  binarySha256: identity.binarySha256, assetManifest: acquisition.assetManifest,
});
assert.deepEqual(binding, {
  tree: receipt.tree, runId: acquisition.runId, invocation, script: row.script,
  scriptSha256: plan.scriptSha256[invocation], artifactDigest: receipt.artifactDigest,
  acquisitionDigest: hashJson(acquisition), binarySha256: identity.binarySha256,
  servedAssetsSha256: identity.servedAssetsSha256,
});

const workflowAssets = {};
for (const [kind, name] of [["waveformAssets", "waveform-assets.json"], ["mpeg2Assets", "mpeg2-assets.json"]]) {
  workflowAssets[kind] = await json(name);
  assert.deepEqual(workflowAssets[kind], proof[kind]);
  for (const stage of ["before", "after"]) {
    const snapshot = await json(`product-${stage}.json`);
    assert.deepEqual(snapshot[kind], workflowAssets[kind]);
  }
}
function assetDigest(assets) {
  return hashJson(Object.entries(assets).sort(([left], [right]) => left.localeCompare(right, "en")));
}
const contextBinding = { ...binding, ...(Object.hasOwn(recipe, "pilot") ? { pilot: recipe.pilot } : {}) };
if (hostedScope && invocation !== "priors/default") {
  contextBinding.executionScope = "hosted-cpu";
}
const context = { before: contextBinding, after: contextBinding, ...success };
if (invocation === "fusion/configured-tier" || invocation === "fusion/direct-remote") {
  const args = acquisition.argv.slice(1);
  const tier = { "--tier-a": "A", "--tier-b": "B", "--tier-c": "C" }[args.at(-1)];
  assert(tier, "the registered Fusion invocation is missing its renderer selector");
  assert.deepEqual(args, invocation === "fusion/direct-remote" ? ["--direct-remote", "--tier-a"] : [args.at(-1)]);
  contextBinding.tier = tier;
}
if (invocation.startsWith("documents/")) {
  contextBinding.pythonSha256 = sha(await readFile(started.environment.OCELLI_PYTHON));
  contextBinding.tier = started.environment.OCELLI_F258_TIER;
}
if (invocation === "documents/remote-volume-capture") {
  context.remoteVolumeStanding = { ...binding, args: acquisition.argv.slice(1), tier: contextBinding.tier,
    direct: direct.direct, logSha256: direct.sha256 };
}
if (invocation === "slab/remote-four-blends") {
  context.sealedRegistration = {
    tree: binding.tree, artifactDigest: binding.artifactDigest, harnessTree: acquisition.harnessTree,
    invocation, script: row.script, args: acquisition.argv.slice(1), scriptSha256: binding.scriptSha256,
    status: receipt.runs[index].status, direct: direct.direct,
  };
}
if (invocation === "waveform/default") {
  contextBinding.waveformSha256 = workflowAssets.waveformAssets["/lib/ocelli-core/waveform.js"];
  contextBinding.dpr = 1;
}
if (recipe.bindings.OCELLI_WORKFLOW_WAVEFORM_ASSETS) {
  const { waveformAssetDigest } = await import(pathToFileURL(join(plan.repo, browser, "remote-waveform-case-receipts.mjs")));
  contextBinding.waveformAssetsSha256 = waveformAssetDigest(workflowAssets.waveformAssets);
  contextBinding.dpr = Number(started.environment.F265_DPR ?? "1");
}
if (invocation === "view-tools/default") {
  const authority = plan.mpeg2Authority;
  assert.equal(authority.profile, receipt.profile ?? "portable");
  contextBinding.mpeg2AssetsSha256 = assetDigest(workflowAssets.mpeg2Assets);
  contextBinding.mpeg2FixtureAuthority = authority.mode;
  contextBinding.mpeg2FixtureAuthoritySha256 = authority.sha256;
  context.mpeg2FixtureProfile = authority.profile;
  context.mpeg2FixtureManifestBytes = await sidecar({
    path: "mpeg2-fixture-authority", sha256: authority.sha256,
  }, "mpeg2-fixture-authority");
}

const output = { binding, viewerEvidence: [], scopedObservations: [] };
const text = full.toString("utf8");
for (const specification of recipe.normalizers) {
  assert(/^[-\w]+\.mjs$/u.test(specification.module), "invalid staged normalizer path");
  const path = join(plan.repo, browser, specification.module);
  currentGit(["ls-files", "--error-unmatch", "--", path]);
  const { [specification.export]: normalize } = await import(pathToFileURL(path).href);
  const input = text.split(/\r?\n/u).filter(line => {
    const head = prefixes.find(prefix => line.startsWith(prefix));
    if (!head) return true;
    if (invocation === "view-tools/default") {
      const isMpeg2 = specification.export === "normalizeMpeg2Scrubber";
      if ((head === "F262_MPEG2_SCRUBBER ") !== isMpeg2) return false;
    }
    if (!specification.packets) return true;
    const packet = JSON.parse(line.slice(head.length));
    return specification.packets.includes(packet.name ?? packet.case ?? null);
  }).join("\n");
  const record = normalize(input, context);
  assert.deepEqual(record.binding, contextBinding);
  output.viewerEvidence.push(...(record.viewerEvidence ?? []));
  output.scopedObservations.push(...(record.scopedObservations ?? []));
}
process.stdout.write(JSON.stringify(output, null, 2) + "\n");
