// Unit tests for the driver's argument parsing, and for the one guard that
// stands between a typo and the canonical reference render.
//
// `tools/oracle/out/` holds the 89 frames F-011 reads, and `prepareOutput`
// empties its target before rendering. So `--rows` plus the canonical `--out`
// would replace the whole corpus render with a subset, and the only thing
// stopping that is one comparison in `parseArgs`. Before this file, nothing in
// the repository watched it: deleting the guard outright left every test green
// and `eslint` silent.

import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, statSync } from "node:fs";
import { mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright";

import { DEFAULT_OUT, assertReferenceEnvironment, freshReformatProblems, hasStableDraw, openPage, parseArgs, readReferenceDeclarations, runOracle } from "../run.mjs";
import { buildStablePage } from "../build-stable-page.mjs";
import { FAULTS, faultedParams } from "../src/faults.mjs";
import { resolveVoi } from "../src/voi.mjs";
import { isInside, sameDirectory } from "../src/output.mjs";

test("with no arguments, every check is on and the output is canonical", () => {
  const options = parseArgs([]);
  // Not `assert.equal(options.out, DEFAULT_OUT)`. That is the constant
  // `parseArgs` initialises from compared with itself, and it holds whatever
  // the constant is.
  //
  // **And going through the guard does not fix that**, which the S03 review's
  // ninth pass measured. `--rows` into `options.out` reaches
  // `isInside(options.out, DEFAULT_OUT)`, and `options.out` IS `DEFAULT_OUT`
  // here, so `isInside(x, x)` holds for every `x` and the refusal fires
  // whatever the constant says. Pointing `DEFAULT_OUT` at `oraclePath(
  // "outputs")` left that `assert.throws` green and reddened only the line
  // below. `args_test.mjs`'s own "--rows into the canonical output is
  // refused, absolutely spelled" covers the guard, so this test asserts the
  // one thing that is about the DEFAULT: that it names the directory the
  // guard protects, spelled out rather than taken from the constant.
  assert.ok(options.out.endsWith(join("tools", "oracle", "out")));
  assert.equal(options.rows, null);
  assert.equal(options.inject, null);
  assert.equal(options.once, false);
  assert.equal(options.unit, true);
  assert.equal(options.metadataCheck, true);
  assert.equal(options.selfTest, true);
  assert.equal(options.reportUnsupported, false);
});

test("each --no- flag turns off exactly its own check", () => {
  assert.equal(parseArgs(["--no-unit"]).unit, false);
  assert.equal(parseArgs(["--no-unit"]).metadataCheck, true);
  assert.equal(parseArgs(["--no-metadata-check"]).metadataCheck, false);
  assert.equal(parseArgs(["--no-self-test"]).selfTest, false);
  assert.equal(parseArgs(["--once"]).once, true);
});

test("alternate Chromium uses an explicit executable and a fresh separate output", async () => {
  const out = await mkdtemp(join(tmpdir(), "oracle-alternate-existing-"));
  const executable = join(out, "chromium");
  const selected = ["--chromium-executable", executable];
  const args = [...selected, "--out", out];
  try {
    assert.equal(parseArgs(args).chromiumExecutable, executable);
    assert.equal(parseArgs([]).chromiumExecutable, null);
    assert.throws(() => parseArgs(selected), /requires a separate reference output/);
    assert.throws(() => parseArgs([...selected, "--out", join(DEFAULT_OUT, "alternate")]),
      /requires a separate reference output/);
    const sentinel = join(out, "run.json");
    await writeFile(sentinel, "retained");
    await assert.rejects(runOracle(args), { code: "EEXIST" });
    assert.equal(await readFile(sentinel, "utf8"), "retained");
  } finally {
    await rm(out, { recursive: true, force: true });
  }
});

test("an alternate Chromium refuses a different renderer or backend", () => {
  const alternate = parseArgs([
    "--chromium-executable", join(tmpdir(), "chromium"),
    "--out", join(tmpdir(), "oracle-alternate-renderer-probe"),
  ]);
  const rendering = {
    renderer: "Synthetic SwiftShader", effectiveRenderBackend: "gpu",
    softwareRasterizer: true, webgl: true, webgl2: true,
    useCPURendering: false, devicePixelRatio: 1,
  };
  assert.doesNotThrow(() => assertReferenceEnvironment({ rendering }, alternate));
  for (const changed of [
    { renderer: "Different software rasterizer" },
    { effectiveRenderBackend: "cpu" },
    { webgl: false },
  ]) {
    assert.throws(
      () => assertReferenceEnvironment({ rendering: { ...rendering, ...changed } }, alternate),
      /alternate Chromium requires the SwiftShader WebGL2 GPU rendering path/,
    );
  }
});

test("reference inputs and recorded digests use the same bytes", async () => {
  const directory = await mkdtemp(join(tmpdir(), "ocelli-oracle-input-"));
  try {
    const renderParamsPath = join(directory, "render-params.json");
    const first = '{"fixture":"first"}';
    const second = '{"fixture":"second"}';
    await writeFile(renderParamsPath, first);
    const captured = await readReferenceDeclarations({ renderParamsPath });
    await writeFile(renderParamsPath, second);
    const changed = await readReferenceDeclarations({ renderParamsPath });
    assert.deepEqual(captured.spec, { fixture: "first" });
    assert.equal(captured.inputDigests.renderParamsSha256,
      createHash("sha256").update(first).digest("hex"));
    assert.deepEqual(changed.spec, { fixture: "second" });
    assert.notEqual(captured.inputDigests.renderParamsSha256, changed.inputDigests.renderParamsSha256);
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});

test("reference page setup closes a launched browser on failure", async (t) => {
  const setupError = new Error("synthetic navigation failure");
  let browserCloses = 0;
  const page = { on() {}, async goto() { throw setupError; } };
  t.mock.method(chromium, "launch", async () => ({
    async newContext() { return { async newPage() { return page; } }; },
    async close() { browserCloses += 1; },
  }));
  const which = { document: "index.html" };
  const params = { canvas: { width: 10, height: 10 } };
  await assert.rejects(openPage("http://127.0.0.1", params, which, parseArgs([])), setupError);
  assert.equal(browserCloses, 1);
});

test("reference page closes its browser even when context shutdown fails", async (t) => {
  const closeError = new Error("synthetic context shutdown failure");
  let browserCloses = 0;
  const page = { on() {}, async goto() {}, async waitForFunction() {}, async evaluate() { return {}; } };
  t.mock.method(chromium, "launch", async () => ({
    async newContext() {
      return { async newPage() { return page; }, async close() { throw closeError; } };
    },
    version() { return "151.0.1.2"; },
    async close() { browserCloses += 1; },
  }));
  const which = { document: "index.html" };
  const params = { canvas: { width: 10, height: 10 } };
  const session = await openPage("http://127.0.0.1", params, which, parseArgs([]));
  await assert.rejects(session.close(), closeError);
  assert.equal(browserCloses, 1);
});

test("the stable reference is explicit and requires full separate execution", () => {
  assert.equal(parseArgs([]).strictStableDevelopment, false);
  const out = resolve(tmpdir(), "oracle-stable-reference");
  const install = resolve(tmpdir(), "oracle-approved-stable-install");
  const args = ["--strict-stable-development", "--stable-install", install, "--out", out];
  const options = parseArgs(args);
  assert.equal(options.strictStableDevelopment, true);
  assert.equal(options.stableInstall, install);
  assert.equal(options.out, out);
  assert.throws(() => parseArgs(["--stable-install", install]), /requires --strict-stable-development/);
  assert.throws(() => parseArgs(["--strict-stable-development", "--out", out]), /requires --stable-install/);
  for (const selection of [
    ["--once"], ["--no-unit"], ["--no-metadata-check"], ["--no-self-test"],
    ["--rows", "syntax/"], ["--colour-observation", "example"], ["--report-unsupported"],
    ["--out", DEFAULT_OUT], ["--out", join(DEFAULT_OUT, "stable")],
  ]) {
    assert.throws(() => parseArgs([...args, ...selection]), /fresh separate --out and all checks/);
  }
});

test("stable output never replaces an earlier directory", async () => {
  const out = await mkdtemp(join(tmpdir(), "oracle-stable-existing-"));
  try {
    const prior = join(out, "run.json");
    await writeFile(prior, "retained");
    await assert.rejects(
      runOracle(["--strict-stable-development", "--stable-install", out, "--out", out]),
      { code: "EEXIST" },
    );
    assert.equal(await readFile(prior, "utf8"), "retained");
  } finally {
    await rm(out, { recursive: true, force: true });
  }
});

test("the stable builder refuses a different lock before creating any build output", async () => {
  const install = await mkdtemp(join(tmpdir(), "oracle-stable-other-lock-"));
  try {
    const output = join(install, "out");
    await writeFile(join(install, "package-lock.json"), '{"lockfileVersion":3}\n');
    await assert.rejects(buildStablePage(install, output), /reference-5\.28\.0: package-lock\.json SHA-256/);
    assert.equal(existsSync(output), false);
  } finally {
    await rm(install, { recursive: true, force: true });
  }
});

test("stable reformats require fresh WebGL2 pixels on the declared axes", () => {
  const draw = { version: "WebGL 2.0", width: 8, height: 8, drawsBeforeCopy: 1 };
  assert.equal(hasStableDraw(draw), true);
  assert.equal(hasStableDraw({ ...draw, version: "WebGL 1.0" }), false);
  const orientations = ["AXIAL", "SAGITTAL", "CORONAL"];
  const frames = [
    { orientation: "AXIAL", camera: { viewPlaneNormal: [0, 0, -1], viewUp: [0, -1, 0] } },
    { orientation: "SAGITTAL", camera: { viewPlaneNormal: [1, 0, 0], viewUp: [0, 0, 1] } },
    { orientation: "CORONAL", camera: { viewPlaneNormal: [0, -1, 0], viewUp: [0, 0, 1] } },
  ];
  assert.deepEqual(freshReformatProblems({ frames }, [draw, draw, draw], orientations, 1e-6), []);
  assert.match(freshReformatProblems({ frames }, [draw, null, draw], orientations, 1e-6)[0],
    /SAGITTAL.*fresh WebGL2/);
  assert.match(freshReformatProblems({ frames }, [draw, draw], orientations, 1e-6)[0],
    /all three fixed reformats/);
  frames[2].camera.viewPlaneNormal = [1, 0, 0];
  assert.match(freshReformatProblems({ frames }, [draw, draw, draw], orientations, 1e-6)[0],
    /CORONAL.*fixed patient axes/);
});

test("an unknown argument is refused rather than ignored", () => {
  assert.throws(() => parseArgs(["--nonsense"]), /unknown argument --nonsense/);
  assert.throws(() => parseArgs(["rows"]), /unknown argument rows/);
});

// A flag whose value went missing would otherwise become `undefined` and
// surface much later as an unrelated error.
test("a flag with a missing or empty value is refused", () => {
  for (const flag of ["--out", "--rows", "--inject", "--colour-observation"]) {
    assert.throws(() => parseArgs([flag]), new RegExp(`${flag} needs a value`));
    assert.throws(() => parseArgs([flag, ""]), new RegExp(`${flag} needs a value`));
    assert.throws(
      () => parseArgs([flag, "--once"]),
      new RegExp(`${flag} needs a value`),
    );
  }
});

test("--out is resolved, so a relative spelling is an absolute path", () => {
  assert.equal(parseArgs(["--out", "somewhere"]).out, resolve("somewhere"));
  assert.ok(parseArgs(["--out", "somewhere"]).out.startsWith(sep));
});

// ---------------------------------------------------------------------------
// The guard over the canonical output
// ---------------------------------------------------------------------------

test("--rows into the canonical output is refused, absolutely spelled", () => {
  assert.throws(
    () => parseArgs(["--rows", "syntax/", "--out", DEFAULT_OUT]),
    /must name a directory outside/,
  );
});

// The spelling that defeated the string comparison, and the one the usage text
// prints. It is a relative path from the repository root.
test("--rows into the canonical output is refused, relatively spelled", () => {
  const saved = process.cwd();
  try {
    process.chdir(resolve(DEFAULT_OUT, "..", "..", ".."));
    assert.throws(
      () => parseArgs(["--rows", "syntax/", "--out", "tools/oracle/out"]),
      /must name a directory outside/,
    );
    process.chdir(resolve(DEFAULT_OUT, ".."));
    assert.throws(
      () => parseArgs(["--rows", "syntax/", "--out", "out"]),
      /must name a directory outside/,
    );
    assert.throws(
      () => parseArgs(["--rows", "syntax/", "--out", "./out/"]),
      /must name a directory outside/,
    );
  } finally {
    process.chdir(saved);
  }
});

// `realpathSync` does not normalise case on macOS, so a case-only variant
// survives resolving and names the same directory on a case-insensitive
// filesystem. Skipped where the filesystem is case-sensitive, because there
// the two really are different directories.
/** Whether the filesystem itself says these are one directory. */
function namesTheSameDirectory(left, right) {
  try {
    const a = statSync(left);
    const b = statSync(right);
    return a.dev === b.dev && a.ino === b.ino;
  } catch {
    return false;
  }
}

test("--rows into the canonical output is refused, case-only variant", (t) => {
  const shouted = `${DEFAULT_OUT.slice(0, -3)}OUT`;
  if (!namesTheSameDirectory(DEFAULT_OUT, shouted)) {
    // A case-sensitive filesystem, or no canonical output to ask about. Both
    // are honest boundaries and neither is a pass, so this reports as SKIPPED
    // rather than returning green. Until the eighth review pass it returned,
    // and the gate runs this suite after `prepareOutput` has been near that
    // directory, so a skip and a pass were the same observation.
    t.skip(`${shouted} is not the same directory as ${DEFAULT_OUT}`);
    return;
  }
  assert.throws(
    () => parseArgs(["--rows", "syntax/", "--out", shouted]),
    /must name a directory outside/,
  );
});

// A subdirectory of the canonical output would not destroy the reference
// render, it would nest a partial one inside it.
test("--rows into a subdirectory of the canonical output is refused", () => {
  assert.throws(
    () => parseArgs(["--rows", "syntax/", "--out", join(DEFAULT_OUT, "sub")]),
    /must name a directory outside/,
  );
  assert.throws(
    () => parseArgs(["--rows", "syntax/", "--out", join(DEFAULT_OUT, "a", "b")]),
    /must name a directory outside/,
  );
});

// The two spellings a string prefix test would have missed, applied to the
// PARENT. These are the same case-only and symlink spellings the whole-
// directory tests cover, one level up, and they were accepted until the
// containment test started asking `sameDirectory` about every ancestor.
test("--rows into a subdirectory of a case-only spelling is refused", (t) => {
  const shouted = `${DEFAULT_OUT.slice(0, -3)}OUT`;
  if (!namesTheSameDirectory(DEFAULT_OUT, shouted)) {
    // Skipped, not passed, for the reason given on the whole-directory case.
    t.skip(`${shouted} is not the same directory as ${DEFAULT_OUT}`);
    return;
  }
  assert.throws(
    () => parseArgs(["--rows", "syntax/", "--out", join(shouted, "sub")]),
    /must name a directory outside/,
  );
});

test("--rows into a subdirectory of a symlink is refused", async (t) => {
  if (!existsSync(DEFAULT_OUT)) {
    t.skip("a symlink needs a target, and there is no canonical output here");
    return;
  }
  const base = await mkdtemp(join(tmpdir(), "ocelli-args-test-"));
  try {
    const link = join(base, "link-to-out");
    await symlink(DEFAULT_OUT, link);
    assert.throws(
      () => parseArgs(["--rows", "syntax/", "--out", join(link, "sub")]),
      /must name a directory outside/,
    );
  } finally {
    await rm(base, { recursive: true, force: true });
  }
});

// A sibling that merely shares a name prefix is NOT inside.
test("--rows into a sibling sharing a name prefix is allowed", () => {
  const sibling = `${DEFAULT_OUT}-old`;
  assert.equal(
    parseArgs(["--rows", "syntax/", "--out", sibling]).out,
    sibling,
  );
});

test("--rows into a directory of its own is allowed", () => {
  const options = parseArgs(["--rows", "syntax/", "--out", join(tmpdir(), "oc")]);
  assert.equal(options.rows, "syntax/");
  assert.equal(options.out, resolve(join(tmpdir(), "oc")));
});

// A symlink is the third spelling of one directory, and the one neither
// resolving nor case folding would catch.
//
// Guarded on the canonical output EXISTING, and that is the honest boundary
// rather than a convenience. A symlink can only point at something, so the
// identity test needs a target, and if there is no canonical output there is
// no reference render to protect. The gate runs this suite AFTER
// `prepareOutput` has emptied the directory, so on a gate run this returns
// early, which is why the boundary is written down here and in
// `sameDirectory`'s own comment rather than discovered later.
test("--rows into a symlink to the canonical output is refused", async (t) => {
  if (!existsSync(DEFAULT_OUT)) {
    t.skip("a symlink needs a target, and there is no canonical output here");
    return;
  }
  const base = await mkdtemp(join(tmpdir(), "ocelli-args-test-"));
  try {
    const link = join(base, "link-to-out");
    await symlink(DEFAULT_OUT, link);
    assert.throws(
      () => parseArgs(["--rows", "syntax/", "--out", link]),
      /must name a directory outside/,
    );
  } finally {
    await rm(base, { recursive: true, force: true });
  }
});

// The same guard with no filesystem in it at all, so something asserts the
// symlink and case behaviour on every run including a gate run.
test("isInside walks by identity, not by string prefix", async () => {
  const base = await mkdtemp(join(tmpdir(), "ocelli-args-test-"));
  try {
    const real = join(base, "real");
    await mkdir(join(real, "deep", "deeper"), { recursive: true });
    const link = join(base, "link");
    await symlink(real, link);
    assert.equal(isInside(real, real), true);
    assert.equal(isInside(join(real, "deep", "deeper"), real), true);
    assert.equal(isInside(join(link, "deep"), real), true);
    assert.equal(isInside(base, real), false);
    // A sibling sharing a name prefix is not inside, which is what a string
    // prefix test would have got wrong in the other direction.
    await mkdir(`${real}-old`);
    assert.equal(isInside(`${real}-old`, real), false);
  } finally {
    await rm(base, { recursive: true, force: true });
  }
});

test("sameDirectory answers by identity where both paths exist", async () => {
  const base = await mkdtemp(join(tmpdir(), "ocelli-args-test-"));
  try {
    const real = join(base, "real");
    await mkdir(real);
    const link = join(base, "link");
    await symlink(real, link);
    assert.equal(sameDirectory(real, link), true);
    assert.equal(sameDirectory(real, join(base, "real", "..", "real")), true);
    assert.equal(sameDirectory(real, base), false);
    // Neither exists, so the resolved strings are the answer.
    assert.equal(sameDirectory(join(base, "no"), join(base, "no")), true);
    assert.equal(sameDirectory(join(base, "no"), join(base, "other")), false);
  } finally {
    await rm(base, { recursive: true, force: true });
  }
});

test("the canonical output without --rows is the normal case and is allowed", () => {
  assert.equal(parseArgs(["--out", DEFAULT_OUT]).out, DEFAULT_OUT);
  assert.equal(parseArgs([]).out, DEFAULT_OUT);
});

// ---------------------------------------------------------------------------
// Injection
// ---------------------------------------------------------------------------

test("an injected run turns off everything that would fail with it", () => {
  const options = parseArgs(["--inject", "truncate"]);
  assert.equal(options.inject, "truncate");
  assert.equal(options.once, true);
  assert.equal(options.unit, false);
  assert.equal(options.metadataCheck, false);
  assert.equal(options.selfTest, false);
});

test("every declared fault name parses", () => {
  for (const name of Object.keys(FAULTS)) {
    assert.equal(parseArgs(["--inject", name]).inject, name);
  }
});

// A plain `FAULTS[name]` lookup resolves through Object.prototype, so
// `constructor`, `toString` and `hasOwnProperty` were all truthy and all
// accepted. Each injects nothing, so the run rendered normally and reported
// green having broken nothing.
test("a fault name inherited from Object.prototype is refused", () => {
  for (const name of ["constructor", "toString", "hasOwnProperty", "__proto__"]) {
    assert.throws(
      () => parseArgs(["--inject", name]),
      /unknown fault/,
      `${name} was accepted as a fault name`,
    );
  }
});

test("an unknown fault name is refused, and the message names the real ones", () => {
  assert.throws(() => parseArgs(["--inject", "nonsense"]), /unknown fault/);
  assert.throws(
    () => parseArgs(["--inject", "nonsense"]),
    new RegExp(Object.keys(FAULTS)[0]),
  );
});


test("colour observations cannot overwrite the default reference run", () => {
  assert.throws(()=>parseArgs(["--colour-observation","rgb-window"]),/subset of the corpus/);
  const options=parseArgs(["--colour-observation","rgb-window","--out",join(tmpdir(),"own-colour-observation")]);
  assert.equal(options.colourObservation,"rgb-window");
  assert.equal(options.rows,null);
});


test("bad-voi-source binds the declared fault to the actual invalid-source refusal", () => {
  const fault = FAULTS["bad-voi-source"];
  assert.equal(fault.boundary, "internal");
  assert.equal(fault.expect, 'The only sources are "file", "none" and "explicit-colour"');
  const params = faultedParams("bad-voi-source", { voi: { source: "file" } });
  assert.deepEqual(params.voi, { source: "whatever" });
  assert.throws(() => resolveVoi(params.voi, {}), (error) => {
    assert(error instanceof Error);
    assert(error.message.includes(fault.expect), "the injected refusal must satisfy its declared reason");
    return true;
  });
});

// Substitute only the child-driver transport. The actual self-test caller
// must reject the wrong boundary even when it carries the identical text.
test("bad-voi-source self-test requires its target row at the internal boundary", async () => {
  const temp = await mkdtemp(join(tmpdir(), "oracle-fault-boundary-"));
  const sourceUrl = new URL("./faults.mjs", import.meta.url);
  let response;
  try {
    globalThis.__oracleFaultDriverFixture = async (args) => {
      assert.deepEqual(args.slice(0, 4), ["--inject", "bad-voi-source", "--rows", "syntax/reference_mono12.dcm"]);
      return response;
    };
    let source = await readFile(sourceUrl, "utf8");
    const declaration = "function runDriver(args, cwd)";
    assert.equal(source.split(declaration).length, 2);
    source = source.replace(declaration, "function unusedDriverTransport(args, cwd)")
      .replace(/from "(\.[^"]+)"/g, (_match, name) => 'from "' + new URL(name, sourceUrl).href + '"');
    source += "\nconst runDriver = globalThis.__oracleFaultDriverFixture;\n";
    const path = join(temp, "self-test.mjs"); await writeFile(path, source);
    const { runSelfTest } = await import(pathToFileURL(path).href);
    const message = 'render-params.json declares VOI source "whatever". The only sources are "file", "none" and "explicit-colour".';
    const failure = (boundary, row, reason) => `  ${boundary}: ${row} (1.2.840.10008.1.2.1) failed and unsupported.json does not account for it: ${reason}`;
    const actual = failure("internal", "syntax/reference_mono12.dcm", message);
    const cases = [
      { label: "actual internal failure", code: 1, output: actual, accepted: true },
      { label: "CRLF internal failure", code: 1, output: actual + "\r\n", accepted: true },
      { label: "evaluation error with identical reason", code: 1, output: "page.evaluate: Error: " + message, accepted: false },
      { label: "another boundary plus console text", code: 1, output: failure("presented", "syntax/reference_mono12.dcm", message) + "\n    [index.html] [log] internal: " + message, accepted: false },
      { label: "another target row", code: 1, output: failure("internal", "syntax/another.dcm", message), accepted: false },
      { label: "unrelated row failure plus console reason", code: 1, output: failure("internal", "syntax/reference_mono12.dcm", "another guard refused") + "\n    [index.html] [log] " + message, accepted: false },
      { label: "successful process with failure text", code: 0, output: actual, accepted: false },
    ];
    for (const item of cases) {
      response = { code: item.code, stdout: "", stderr: item.output };
      const result = await runSelfTest("bad-voi-source");
      assert.equal(result.ok, item.accepted, item.label);
      assert.equal(result.observed.length, 1);
      assert.equal(result.problems.length, item.accepted ? 0 : 1);
    }
  } finally {
    delete globalThis.__oracleFaultDriverFixture;
    await rm(temp, { recursive: true, force: true });
  }
});
