// F-262 entry for an independently bound browser acquisition.
// The staged catalogue and the viewer's actual More route are separate inputs.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { readFile, realpath } from "node:fs/promises";
import { basename, dirname, isAbsolute, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { collectMoreWorkflowRows } from "./rendered-workflows.mjs";
import { observeServedAssets } from "./workflow-case-receipts.mjs";
import { validateInventory } from "./workflow-coverage.mjs";
import { normalizeStandingEvidence } from "./assemble-workflow-proof.mjs";
import { equippedProfile, nativeVideoInvocation, nativeVideoProfile, nativeVideoScope, normalizeNativeVideo }
  from "./native-video-case-receipts.mjs";
import { verifyMpeg2FixtureAuthority } from "./mpeg2-scrubber-case-receipts.mjs";

const repo = fileURLToPath(new URL("../../../../", import.meta.url));
const digest = /^[a-f0-9]{64}$/u;
const hash = bytes => createHash("sha256").update(bytes).digest("hex");
const git = (...args) => execFileSync("git", args, { cwd: repo, maxBuffer: 24 * 1024 * 1024 });
const staged = path => git("show", ":" + path);
const here = name => fileURLToPath(new URL(name, import.meta.url));
const sortedAssets = assets => Object.entries(assets).sort(([a], [b]) => a.localeCompare(b, "en"));

function verifyExecutionScope(input, deviceCasesPending) {
  if (deviceCasesPending !== undefined) {
    assert.equal(input.executionScope, "hosted-cpu", "acquisition is not a hosted CPU receipt");
    assert.deepEqual(input.deviceCasesPending, deviceCasesPending, "hosted device case registration differs");
  } else {
    assert(!Object.hasOwn(input, "executionScope") && !Object.hasOwn(input, "deviceCasesPending"),
      "hosted CPU receipt cannot certify the complete standing gate");
  }
}

export function verifyInventoryBinding(proof, expected) {
  assert.equal(proof.profile ?? "portable", expected.profile ?? "portable", "acquisition browser profile differs");
  verifyExecutionScope(proof, expected.deviceCasesPending);
  assert.equal(proof.tree, expected.tree, "acquisition tree differs from the staged inventory");
  assert.equal(proof.binarySha256, expected.binarySha256, "acquisition viewer binary differs");
  assert.match(expected.binarySha256, digest);
  const assets = proof.assets;
  for (const [route, sha] of Object.entries(expected.documents)) {
    assert.match(sha, digest);
    assert.equal(assets[route], sha, "acquisition route differs from the staged document: " + route);
  }
  const servedAssetsSha256 = hash(JSON.stringify(sortedAssets(assets)));
  assert.equal(proof.servedAssetsSha256, servedAssetsSha256, "acquisition served asset manifest differs");
  const identity = { schema: "f262-named-product-v1", tree: proof.tree,
    binarySha256: proof.binarySha256, servedAssetsSha256 };
  const artifactDigest = hash(JSON.stringify(identity));
  assert.equal(proof.artifactDigest, artifactDigest, "acquisition artifact digest differs");
  assert.ok(proof.viewerEvidence.length > 0, "acquisition includes no named observations");
  for (const item of [...proof.viewerEvidence, ...(proof.scopedObservations ?? [])]) {
    assert.equal(item.tree, expected.tree, "named observation tree differs");
    assert.equal(item.artifactDigest, artifactDigest, "named observation comes from another served artifact");
  }
  return artifactDigest;
}

async function fileHash(path) {
  const digest = createHash("sha256");
  for await (const chunk of createReadStream(path)) digest.update(chunk);
  return digest.digest("hex");
}

export async function verifyMeasuredReports(referenceEvidence, proofDirectory) {
  for (const receipt of referenceEvidence) {
    if (receipt.method !== "measured") continue;
    const report = await realpath(resolve(proofDirectory, receipt.pair.report));
    const command = [
      "import json, sys",
      "sys.path.insert(0, 'scripts')",
      "from verify_ledger import comparison_evidence",
      "print(json.dumps(comparison_evidence(sys.argv[1])))",
    ].join("\n");
    const checked = JSON.parse(execFileSync(process.env.OCELLI_PYTHON || "python3",
      ["-B", "-c", command, report], { cwd: repo }));
    assert.equal(checked.reportSha256, receipt.pair.reportSha256, "measured comparison file differs");
    const reportBytes = await readFile(report);
    assert.equal(hash(reportBytes), checked.reportSha256, "measured comparison changed while being checked");
    const roles = JSON.parse(reportBytes);
    const reference = await realpath(resolve(roles.reference, "run.json"));
    const candidate = await realpath(resolve(roles.candidate, "run.json"));
    assert.notEqual(reference, candidate, "measured comparison shares one role file");
    const referenceBytes = await readFile(reference);
    assert.equal(hash(referenceBytes), receipt.pair.referenceSha256, "measured reference role differs");
    assert.equal(await fileHash(candidate), receipt.pair.candidateSha256, "measured candidate role differs");
    const referenceRun = JSON.parse(referenceBytes);
    assert.equal(referenceRun.packages?.["@cornerstonejs/core"], receipt.version, "measured role uses another pin");
  }
}

async function readNativeSidecar(directory, sidecar) {
  assert.ok(digest.test(sidecar?.sha256 ?? ""), "native capture file needs a sealed digest");
  const path = await realpath(resolve(directory, sidecar.path));
  const within = relative(directory, path);
  assert(within && within !== ".." && !within.startsWith(`..${sep}`) && !isAbsolute(within),
    "native capture file must be receipt-local");
  const bytes = await readFile(path);
  assert.equal(hash(bytes), sidecar.sha256, "native capture file differs from its sealed digest");
  return bytes;
}

export async function verifyStandingProducts(directory, standing, proof) {
  const root = await realpath(directory);
  const read = (path, sha256) => readNativeSidecar(root, { path, sha256 });
  const [beforeBytes, afterBytes, log] = await Promise.all([
    read("product-before.json", standing.productProofs?.beforeSha256),
    read("product-after.json", standing.productProofs?.afterSha256),
    read("gate.log", standing.aggregate?.sha256),
  ]);
  const direct = JSON.parse(await readFile(resolve(root, "gate.direct.json"), "utf8"));
  assert.deepEqual(direct, { log: "gate.log", sha256: hash(log), direct: { status: 0, signal: null } },
    "standing capture did not complete directly");
  assert.deepEqual(standing.aggregate, direct, "standing aggregate differs from the direct capture");
  const { tree, binarySha256, servedAssetsSha256, artifactDigest, assets } = proof;
  const identity = { schema: "f262-named-product-v1", tree, binarySha256, servedAssetsSha256 };
  for (const bytes of [beforeBytes, afterBytes]) {
    const observed = JSON.parse(bytes);
    assert.deepEqual(observed.productIdentity, identity, "standing product identity differs from the inventory");
    assert.deepEqual(observed.assets, assets, "standing served assets differ from the inventory");
    assert.equal(observed.binding?.artifactDigest, artifactDigest, "standing artifact differs from the inventory");
  }
}

export async function verifyStandingRegistration(directory, standing, commands, { tree, profile, readSource, deviceCasesPending }) {
  const root = await realpath(directory);
  const registration = JSON.parse(await readNativeSidecar(root, {
    path: "registration.json", sha256: standing.registrationSha256,
  }));
  assert.equal(registration.tree, tree, "standing registration uses another staged tree");
  assert.equal(registration.profile ?? "portable", profile, "standing registration uses another profile");
  verifyExecutionScope(standing, deviceCasesPending);
  verifyExecutionScope(registration, deviceCasesPending);
  assert.deepEqual(registration.commands, commands, "standing command declarations differ from staged source");
  assert.equal(registration.gateSha256, hash(readSource("bin/ocelli.sh")), "standing gate source differs");
  assert.equal(registration.checkerSha256, hash(readSource("examples/folder-viewer/tests/browser/workflow-commands.py")),
    "standing checker source differs");
  const scripts = new Map();
  for (const { invocation, script } of commands) {
    if (!scripts.has(script)) scripts.set(script, hash(readSource(script)));
    assert.equal(registration.scriptSha256[invocation], scripts.get(script), "standing registered script source differs: " + invocation);
  }
  return registration;
}

export async function collectEquippedNativeEvidence({ directory, standing, registration, proof, scriptSha256 }) {
  assert.equal(standing.profile, nativeVideoProfile);
  const run = standing.runs.at(-1);
  assert.equal(run?.invocation, nativeVideoInvocation, "equipped receipt omitted its terminal native Scrubber");
  assert.equal(run.status, "completed");
  assert.deepEqual(run.direct, { status: 0, signal: null });
  const sidecars = run.nativeVideo;
  assert.equal(sidecars?.scriptSha256, scriptSha256, "native report came from another staged script");
  const capture = await realpath(directory);
  const read = name => readNativeSidecar(capture, sidecars[name]);
  const [beforeBytes, afterBytes, directBytes, startedBytes, reportBytes, assetManifestBytes] = await Promise.all([
    read("preflightBefore"), read("preflightAfter"), read("directReceipt"), read("startedReceipt"),
    read("report"), read("assetManifest"),
  ]);
  const before = JSON.parse(beforeBytes);
  const after = JSON.parse(afterBytes);
  const completed = JSON.parse(directBytes);
  const started = JSON.parse(startedBytes);
  assert.deepEqual(completed, { invocation: run.invocation, direct: run.direct, log: run.log, sha256: run.sha256 });
  assert.equal(started.invocation, nativeVideoInvocation);
  assert.deepEqual(started.argv, [registration.script, ...registration.args]);
  assert.equal(started.environment.OCELLI_VIEWER_BINARY, started.resolved.binary);
  const bindings = started.nativeBindings;
  assert.equal(bindings.OCELLI_F262_EQUIPPED, "1");
  const reportPath = bindings.OCELLI_VIDEO_BROWSER_REPORT;
  const assetsPath = bindings.OCELLI_WORKFLOW_RECEIPTS_ASSETS;
  assert.equal(dirname(reportPath), dirname(assetsPath), "native command used a different report or asset directory");
  assert.equal(basename(reportPath), basename(sidecars.report.path));
  assert.equal(basename(assetsPath), basename(sidecars.assetManifest.path));
  assert.equal(before.acquisition.scriptSha256, scriptSha256);
  const { tree, binarySha256, servedAssetsSha256, artifactDigest, assets } = proof;
  const profile = nativeVideoProfile;
  const productIdentity = { schema: "f262-named-product-v1", tree, binarySha256, servedAssetsSha256 };
  const expected = { productIdentity, artifactDigest, assets, acquisition: before.acquisition };
  const sealedRegistration = { tree, artifactDigest, binarySha256, servedAssetsSha256, profile,
    invocation: run.invocation, script: registration.script, args: registration.args, scriptSha256,
    reportSha256: sidecars.report.sha256, harnessTree: tree, status: run.status, direct: run.direct };
  return normalizeNativeVideo({ before, after, direct: run.direct, reportBytes, assetManifestBytes },
    { profile, registration, expected, sealedRegistration }).viewerEvidence;
}

export function verifyNormalizedEvidence(proof, normalized) {
  assert.deepEqual(proof.viewerEvidence, normalized.viewerEvidence,
    "inventory viewer evidence differs from the sealed named packets");
  assert.deepEqual(proof.scopedObservations ?? [], normalized.scopedObservations,
    "inventory scoped observations differ from the sealed named packets");
}

export async function runInventory({ proofPath, proofSha256, viewer, profile = "portable", hosted = false }) {
  assert(!hosted || profile === "portable", "hosted inventory requires the portable product");
  assert.match(proofSha256, digest, "supply the independently recorded acquisition digest");
  const input = await readFile(proofPath);
  assert.equal(hash(input), proofSha256, "acquisition record digest differs");
  const proof = JSON.parse(input);
  const expectedTree = git("write-tree").toString().trim();
  git("diff", "--quiet", "--");
  const documents = Object.fromEntries([
    ["/", "page.html"], ["/more", "more.html"], ["/use", "use.html"],
  ].map(([route, name]) => [route, hash(staged("examples/folder-viewer/src/" + name))]));
  const commands = (selected, ...args) => JSON.parse(execFileSync(process.env.OCELLI_PYTHON || "python3",
    [here("workflow-commands.py"), repo, "--profile", selected, ...args], { cwd: repo }));
  const mode = hosted ? ["--hosted-cpu"] : [];
  const invocations = commands(profile);
  const executedInvocations = hosted ? commands(profile, ...mode) : invocations;
  const executedNames = new Set(executedInvocations.map(row => row.invocation));
  const deviceCasesPending = hosted
    ? invocations.filter(row => !executedNames.has(row.invocation)).map(row => row.invocation)
    : undefined;
  const binarySha256 = await fileHash(viewer);
  const artifactDigest = verifyInventoryBinding(proof, {
    tree: expectedTree, binarySha256, documents, profile, deviceCasesPending,
  });
  const commandReceipt = resolve(dirname(proofPath), proof.commandsReceipt);
  const commandBytes = await readFile(commandReceipt);
  assert.equal(hash(commandBytes), proof.commandsReceiptSha256, "standing command receipt digest differs");
  const standing = JSON.parse(commandBytes);
  assert.equal(standing.artifactDigest, artifactDigest, "standing commands ran on another served artifact");
  await verifyStandingProducts(dirname(commandReceipt), standing, proof);
  const counts = commands(profile, "--receipt", commandReceipt, "--tree", expectedTree, ...mode);
  assert.equal(await fileHash(commandReceipt), proof.commandsReceiptSha256, "standing command receipt changed");
  const captureDirectory = dirname(commandReceipt);
  const registration = await verifyStandingRegistration(captureDirectory, standing, executedInvocations,
    { tree: expectedTree, profile, readSource: staged, deviceCasesPending });
  const fixture = registration.mpeg2Authority;
  assert.equal(fixture?.profile, profile, "Scrubber fixture authority belongs to another profile");
  assert(!hosted || fixture.mode === "portable-generated", "hosted CPU requires generated synthetic Scrubber fixtures");
  const manifestBytes = await readNativeSidecar(captureDirectory, {
    path: "mpeg2-fixture-authority", sha256: fixture.sha256,
  });
  if (fixture.mode === "approved-corpus") {
    assert.equal(fixture.sha256, hash(staged("corpus/manifest.tsv")), "Scrubber corpus manifest differs from staged source");
  } else {
    const { sourceFiles } = JSON.parse(manifestBytes);
    for (const [path, digest] of Object.entries(sourceFiles)) {
      assert.equal(hash(staged(path)), digest, "Scrubber fixture generator differs from staged source");
    }
  }
  const mpeg2Authority = verifyMpeg2FixtureAuthority({ mode: fixture.mode, profile, manifestBytes, sha256: fixture.sha256 });
  const nativeDeclaration = profile !== nativeVideoProfile
    ? commands(nativeVideoProfile).find(row => row.invocation === nativeVideoInvocation) : undefined;
  assert.deepEqual(counts, { completed: executedInvocations.length, failed: 0, unverified: 0 },
    "not every standing browser command completed successfully");

  verifyNormalizedEvidence(proof, normalizeStandingEvidence(captureDirectory, standing));
  assert(!proof.viewerEvidence.some(row => row.invocation === nativeVideoInvocation || row.providerScope === nativeVideoScope),
    "native evidence must come from the sealed equipped command capture");
  const viewerEvidence = [...proof.viewerEvidence];
  if (profile === nativeVideoProfile) {
    const registration = invocations.at(-1);
    const native = await collectEquippedNativeEvidence({ directory: dirname(commandReceipt), standing,
      registration, proof, scriptSha256: hash(staged(registration.script)) });
    viewerEvidence.push(...native);
  }

  await verifyMeasuredReports(proof.referenceEvidence, dirname(proofPath));
  const catalogue = JSON.parse(staged("examples/folder-viewer/tests/browser/workflows.json"));
  const scopePolicy = JSON.parse(staged("examples/folder-viewer/tests/browser/scope-policy.json"));
  const allocation = JSON.parse(staged("docs/sprints/allocation.json"));
  const backlog = staged("docs/sprints/BACKLOG.md").toString();
  const currentSprint = staged("docs/sprints/CURRENT_SPRINT.md").toString();
  const { chromium } = await loadPlaywright();
  const server = await startViewer(viewer);
  let browser;
  try {
    assert.equal(await observeServedAssets(server.url, proof.assets), proof.servedAssetsSha256);
    browser = await chromium.launch({ headless: true });
    const page = await browser.newPage();
    const moreUrl = new URL("/more", server.url).href;
    const [response, renderedRows] = await Promise.all([
      page.waitForResponse(response => response.url() === moreUrl && response.status() === 200),
      collectMoreWorkflowRows(page, server.url),
    ]);
    assert.equal(hash(await response.body()), documents["/more"], "Chromium rendered different More bytes");
    assert.equal(await observeServedAssets(server.url, proof.assets), proof.servedAssetsSha256);
    assert.equal(await fileHash(viewer), binarySha256, "viewer binary changed during inventory");
    assert.equal(git("write-tree").toString().trim(), expectedTree, "staged tree changed during inventory");
    git("diff", "--quiet", "--");
    const validated = validateInventory({
      expectedTree, tree: proof.tree, artifactDigest, allocation, backlog, currentSprint,
      scopePolicy, invocations, workflows: catalogue.workflows, renderedRows, viewerEvidence, profile, nativeDeclaration,
      referenceProfiles: catalogue.referenceProfiles, referenceEvidence: proof.referenceEvidence,
      scopedObservations: proof.scopedObservations, mpeg2Authority, hostedDeviceCases: deviceCasesPending });
    if (profile === equippedProfile) {
      // F-310. The sealed receipt names the same unavailable workflows the
      // catalogue does, so neither can drop one.
      assert.equal(standing.nativeVideo?.state, "unavailable", "equipped receipt lacks its unavailable native video");
      assert.deepEqual(standing.nativeVideo.workflows, validated.unavailableNativeWorkflows,
        "sealed unavailable native workflows differ from the catalogue");
    }
    return { tree: expectedTree, artifactDigest, workflows: renderedRows.length, profile, ...validated,
      ...(hosted ? { executionScope: "hosted-cpu", deviceCasesPending } : {}) };
  } finally {
    try { await browser?.close(); } finally { await stopByPid(server.pid); }
  }
}

export async function inventoryMain(args, profile) {
  assert.equal(args.length, 4, "usage: workflow-coverage.mjs --inventory|--inventory-hosted PROOF SHA VIEWER");
  const [mode, proofPath, proofSha256, viewer] = args;
  assert(["--inventory", "--inventory-hosted"].includes(mode), "expected --inventory or --inventory-hosted");
  const result = await runInventory({ proofPath, proofSha256, viewer: resolve(viewer), profile,
    hosted: mode === "--inventory-hosted" });
  process.stdout.write(JSON.stringify(result) + "\n");
}
