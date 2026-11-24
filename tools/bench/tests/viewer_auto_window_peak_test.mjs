// Hand checks for subject viewer.auto_window_peak, F-277's instrument. The
// numbers here are computed from the plan's rounds 4 and 5, not copied from
// a run. The file launches no child and needs no browser and no GPU.

import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import test from "node:test";
import { readFile } from "node:fs/promises";
import { EventEmitter } from "node:events";
import vm from "node:vm";

import {
  CACHE_MIB,
  FLOOR_BYTES,
  FRAME_PIXELS,
  MUTANT_RESIDUAL_BYTES,
  POOL_BYTES,
  PREDICTION_BYTES,
  PADDING_ELEMENT_BYTES,
  UPPER_INVALID_BYTES,
  baseDiagnosis,
  caseValidityFailures,
  changedTreeVerdict,
  inspectWindows,
  isPinnedTrailingPadding,
  mutantRejected,
  parseHighWaterMark,
  sawTerminatedAbnormally,
} from "../src/runners/viewer_auto_window_peak.mjs";

const HWM_LINE = "       536870912  maximum resident set size";
const FOOTPRINT_LINE = "       536870912  peak memory footprint";

/** A captured stderr sample with both rusage lines and a viewer log line. */
const VALID_STDERR = [
  "the viewer is listening on http://127.0.0.1:5207/",
  "        0.71 real         2.43 user         0.94 sys",
  FOOTPRINT_LINE,
  HWM_LINE,
  "Command terminated by signal 15",
  "time: command terminated abnormally",
].join("\n");

/** One recorded case that meets every criterion, for the red-per-failure set. */
function validCase(name) {
  return {
    name,
    binary: { path: "/tmp/viewer", sha256: "0".repeat(64) },
    reportedBuild: "release",
    pressure: { before: "1", after: "1" },
    pgrep: { raw: "4242\n", count: 1, pidIsNew: true, viewerPid: 4242 },
    heldBefore: {
      status: 200,
      used: 0,
      files: 0,
      frames: 0,
      inflight: 0,
      budget: CACHE_MIB * 1024 * 1024,
    },
    filePost: { status: 200, heldFlag: "1", id: "0-1" },
    valuePost: { status: 200, source: "decoded" },
    inspectHeldPost: {
      status: 200,
      windowCenter: name === "no-window" ? "" : "40",
      windowWidth: name === "no-window" ? "" : "400",
    },
    heldAfter: {
      status: 200,
      used: 0,
      files: 0,
      frames: 1,
      inflight: 0,
      budget: CACHE_MIB * 1024 * 1024,
    },
    stoppedByRunner: true,
    terminatedAbnormally: true,
    hwm: 536_870_912,
    hwmParsedOnce: true,
    files: { equalLengths: true },
    paddingShape: true,
  };
}

test("the high-water mark is the integer on the named line, parsed once", () => {
  assert.equal(parseHighWaterMark(VALID_STDERR), 536_870_912);
  // The same line with the viewer's own log noise and darwin's footprint
  // line beside it parses to the one figure.
  assert.equal(
    parseHighWaterMark(`${FOOTPRINT_LINE}\nsome viewer log\n${HWM_LINE}\n`),
    536_870_912,
  );
  // Any count other than one is a refusal: no line at all, and two lines.
  assert.throws(() => parseHighWaterMark(`${FOOTPRINT_LINE}\n`), /exactly one/);
  assert.throws(
    () => parseHighWaterMark(`${HWM_LINE}\n${HWM_LINE}\n`),
    /exactly one/,
  );
  assert.throws(() => parseHighWaterMark("no figure here\n"), /exactly one/);
});

test("the terminated-abnormally line is what the SIGTERM ending leaves", () => {
  assert.equal(sawTerminatedAbnormally(VALID_STDERR), true);
  assert.equal(sawTerminatedAbnormally("clean exit, no figures"), false);
});

test("the pinned trailing padding element is the last 36 bytes", () => {
  // The exact element: tag FFFC,FFFC, VR OB, 2 reserved zero bytes, a
  // 4-byte length of 24, and 24 zero bytes of payload.
  const element = Buffer.alloc(PADDING_ELEMENT_BYTES);
  element.writeUInt16LE(0xfffc, 0);
  element.writeUInt16LE(0xfffc, 2);
  element.write("OB", 4, "ascii");
  element.writeUInt32LE(24, 8);
  assert.equal(isPinnedTrailingPadding(element), true);
  assert.equal(isPinnedTrailingPadding(Buffer.concat([Buffer.from([7]), element])), true);
  // A wrong VR, a wrong length and a non-zero payload each refuse.
  const wrongVr = Buffer.from(element);
  wrongVr.write("UL", 4, "ascii");
  assert.equal(isPinnedTrailingPadding(wrongVr), false);
  const wrongLength = Buffer.from(element);
  wrongLength.writeUInt32LE(23, 8);
  assert.equal(isPinnedTrailingPadding(wrongLength), false);
  const dirtyPayload = Buffer.from(element);
  dirtyPayload[20] = 1;
  assert.equal(isPinnedTrailingPadding(dirtyPayload), false);
  assert.equal(isPinnedTrailingPadding(element.subarray(0, 35)), false);
});

test("inspect window fields parse as the empty pair and the stored pair", () => {
  assert.deepEqual(
    inspectWindows('{"windowCenter":"","windowWidth":"","monochrome":true}'),
    { windowCenter: "", windowWidth: "" },
  );
  assert.deepEqual(
    inspectWindows('{"windowCenter":"40","windowWidth":"400"}'),
    { windowCenter: "40", windowWidth: "400" },
  );
  // The parse reads the quoted value, so 400 is not matched by 40.
  const wide = inspectWindows('{"windowCenter":"400","windowWidth":"4001"}');
  assert.equal(wide.windowCenter, "400");
  assert.equal(wide.windowWidth, "4001");
});

test("the base diagnosis derives s, the spread and the fixed checks", () => {
  // Three base differences one milliunit around the prediction: s is the
  // largest absolute deviation, 1000, the spread 2000, and the early check
  // 2 * 1000 + 2 * 2000 = 6000 is far under 67108864.
  const near = baseDiagnosis([
    PREDICTION_BYTES + 1000,
    PREDICTION_BYTES,
    PREDICTION_BYTES - 1000,
  ]);
  assert.equal(near.slack, 1000);
  assert.equal(near.spread, 2000);
  assert.equal(near.floorMet, true);
  assert.equal(near.upperBoundInvalid, false);
  assert.equal(near.earlyResolution, true);
  // A base run below the prediction is taken in absolute value: 5000 under
  // is slack 5000, not negative.
  const under = baseDiagnosis([
    PREDICTION_BYTES - 5000,
    PREDICTION_BYTES,
    PREDICTION_BYTES,
  ]);
  assert.equal(under.slack, 5000);
  assert.equal(under.floorMet, true);
  // One base run under the floor fails the floor while the others pass.
  const low = baseDiagnosis([FLOOR_BYTES - 1, PREDICTION_BYTES, PREDICTION_BYTES]);
  assert.equal(low.floorMet, false);
  assert.equal(low.slack, PREDICTION_BYTES - FLOOR_BYTES + 1);
  // A base difference at or above 339,738,624 is invalid, round 5 D1.
  const high = baseDiagnosis([
    UPPER_INVALID_BYTES,
    PREDICTION_BYTES,
    PREDICTION_BYTES,
  ]);
  assert.equal(high.upperBoundInvalid, true);
  // A base-only case whose 2 * s + 2 * (base spread) reaches 67108864
  // fails the early check and goes back to the coordinator.
  const unresolvable = baseDiagnosis([
    PREDICTION_BYTES - 10_000_000,
    PREDICTION_BYTES,
    PREDICTION_BYTES + 20_000_000,
  ]);
  assert.equal(unresolvable.slack, 20_000_000);
  assert.equal(unresolvable.spread, 30_000_000);
  assert.equal(unresolvable.earlyResolution, false);
});

test("the step 7 verdict sets sigma to the larger spread and checks every run", () => {
  // AC1 rejects even one valid observation below the floor. AC2 cannot
  // turn those rejected baseline observations into a passing optimization.
  for (const base of [
    [FLOOR_BYTES - 1, FLOOR_BYTES - 1, FLOOR_BYTES - 1],
    [FLOOR_BYTES - 1, PREDICTION_BYTES, PREDICTION_BYTES],
    [UPPER_INVALID_BYTES, PREDICTION_BYTES, PREDICTION_BYTES],
  ]) {
    assert.equal(
      changedTreeVerdict(base, [POOL_BYTES, POOL_BYTES, POOL_BYTES]).verdict,
      "coordinator",
    );
  }
  // Base runs exactly at the prediction: s is 0, the base spread is 0. The
  // changed tree's three runs all carry the pool residual, 4,194,304, so
  // sigma is the changed spread, 0, the threshold is the pool alone, and
  // every run is at it, which passes.
  const atPool = changedTreeVerdict(
    [PREDICTION_BYTES, PREDICTION_BYTES, PREDICTION_BYTES],
    [POOL_BYTES, POOL_BYTES, POOL_BYTES],
  );
  assert.equal(atPool.slack, 0);
  assert.equal(atPool.sigma, 0);
  assert.equal(atPool.threshold, POOL_BYTES);
  assert.equal(atPool.verdict, "pass");
  // Sigma includes the judged tree's spread, so a lone outlier widens the
  // threshold with itself and cannot fail alone. A set whose every value
  // sits above the pool with a spread narrower than its largest offset
  // fails: offsets 5000, 1 and 2 spread 4999, the threshold is
  // 4,194,304 + 4,999, and the 5000 run is over it.
  const over = changedTreeVerdict(
    [PREDICTION_BYTES, PREDICTION_BYTES, PREDICTION_BYTES],
    [POOL_BYTES + 5000, POOL_BYTES + 1, POOL_BYTES + 2],
  );
  assert.equal(over.sigma, 4999);
  assert.equal(over.threshold, POOL_BYTES + 4999);
  assert.equal(over.verdict, "fail");
  // The changed tree carrying the larger spread widens sigma. Offsets of
  // 8000, 1000 and 100 over the pool spread 7900, so the threshold is
  // 4,194,304 + 7,900 and the 8000 run is over it, which fails.
  const wider = changedTreeVerdict(
    [PREDICTION_BYTES, PREDICTION_BYTES, PREDICTION_BYTES],
    [POOL_BYTES + 8000, POOL_BYTES + 1000, POOL_BYTES + 100],
  );
  assert.equal(wider.sigma, 7900);
  assert.equal(wider.threshold, POOL_BYTES + 7900);
  assert.equal(wider.verdict, "fail");
  // A base spread of its own widens sigma too, and a changed set inside
  // it passes.
  const baseSpreadWidens = changedTreeVerdict(
    [PREDICTION_BYTES + 4000, PREDICTION_BYTES, PREDICTION_BYTES - 4000],
    [POOL_BYTES + 100, POOL_BYTES + 200, POOL_BYTES + 300],
  );
  assert.equal(baseSpreadWidens.slack, 4000);
  assert.equal(baseSpreadWidens.sigma, 8000);
  assert.equal(baseSpreadWidens.threshold, POOL_BYTES + 12_000);
  assert.equal(baseSpreadWidens.verdict, "pass");
  // A base spread that passes the early check but a changed spread that
  // fails the step 7 re-check reports no AC2 verdict.
  const unresolvable = changedTreeVerdict(
    [PREDICTION_BYTES, PREDICTION_BYTES, PREDICTION_BYTES],
    [POOL_BYTES, POOL_BYTES, POOL_BYTES + 67_108_864],
  );
  assert.equal(unresolvable.resolution, false);
  assert.equal(unresolvable.verdict, "coordinator");
});

test("the named mutant is rejected exactly above the threshold", () => {
  // With no slack, the mutant's 71,303,168 residual is far above the pool.
  assert.equal(mutantRejected(POOL_BYTES + MUTANT_RESIDUAL_BYTES, 0, 0), true);
  // A residual inside the carried slack is not a rejection: with s at
  // 30,000,000 and sigma 3,500,000 the threshold is 37,694,304 and a
  // 5,000,000 residual survives it.
  assert.equal(
    mutantRejected(POOL_BYTES + 5_000_000, 30_000_000, 3_500_000),
    false,
  );
  // The mutant under that same slack is rejected: 71,303,168 is above
  // 37,694,304, and 2 * 30,000,000 + 2 * 3,500,000 = 67,000,000 is still
  // under 67,108,864, so the instrument resolves it.
  assert.equal(
    mutantRejected(POOL_BYTES + MUTANT_RESIDUAL_BYTES, 30_000_000, 3_500_000),
    true,
  );
});

test("each broken criterion names its own failure", () => {
  for (const name of ["windowed", "no-window"]) {
    assert.deepEqual(caseValidityFailures(validCase(name)), []);
  }
  const breaks = (mutate) => {
    const one = validCase("no-window");
    mutate(one);
    return caseValidityFailures(one);
  };
  assert.ok(breaks((one) => { one.files.equalLengths = false; })[0].includes("byte lengths"));
  assert.ok(breaks((one) => { one.binary.sha256 = undefined; })[0].includes("binary identity"));
  assert.ok(breaks((one) => { one.reportedBuild = "debug"; })[0].includes("release"));
  assert.ok(breaks((one) => { one.pressure.after = "2"; })[0].includes("pressure"));
  assert.ok(breaks((one) => { one.pgrep.count = 2; })[0].includes("pgrep"));
  assert.ok(breaks((one) => { one.pgrep.pidIsNew = false; })[0].includes("new"));
  assert.ok(
    breaks((one) => { one.heldBefore.files = 1; })[0].includes("empty census"),
  );
  assert.ok(breaks((one) => { one.heldBefore.budget = 256 * 1024 * 1024; })[0].includes("budget"));
  assert.ok(breaks((one) => { one.filePost.heldFlag = "0"; })[0].includes("X-Ocelli-Held"));
  assert.ok(breaks((one) => { one.valuePost.source = "held"; })[0].includes("decoded"));
  assert.ok(
    breaks((one) => { one.inspectHeldPost.windowCenter = "40"; })[0].includes("window fields"),
  );
  assert.ok(
    breaks((one) => { one.inspectHeldPost.status = 410; })[0].includes("held did not answer 200"),
  );
  assert.ok(breaks((one) => { one.heldAfter.status = 500; })[0].includes("last GET /held"));
  assert.ok(
    breaks((one) => { one.heldAfter.budget = 1; })
      .some((failure) => failure.includes("last /held budget")),
  );
  assert.ok(
    breaks((one) => { one.heldAfter.frames = 0; })
      .some((failure) => failure.includes("take-encoded signature")),
  );
  assert.ok(
    breaks((one) => { one.heldAfter.files = 1; })
      .some((failure) => failure.includes("take-encoded signature")),
  );
  assert.ok(breaks((one) => { one.stoppedByRunner = false; })[0].includes("SIGTERM"));
  assert.ok(
    breaks((one) => { one.terminatedAbnormally = false; })[0].includes("terminated abnormally"),
  );
  assert.ok(breaks((one) => { one.hwm = 0; })[0].includes("high-water mark"));
  assert.ok(breaks((one) => { one.hwmParsedOnce = false; })[0].includes("exactly once"));
  assert.ok(breaks((one) => { one.paddingShape = false; })[0].includes("pinned shape"));
  // The windowed case's inspect fields are its own, and the no-window
  // case's are the empty pair.
  const windowed = validCase("windowed");
  assert.ok(
    caseValidityFailures({
      ...windowed,
      inspectHeldPost: { status: 200, windowCenter: "", windowWidth: "" },
    })[0].includes("window fields"),
  );
});

test("the instrument's fixed constants are the plan's figures", () => {
  assert.equal(FRAME_PIXELS, 67_108_864);
  assert.equal(PREDICTION_BYTES, 268_435_456 + 4_194_304);
  assert.equal(FLOOR_BYTES, 268_435_456);
  assert.equal(POOL_BYTES, 4_194_304);
  assert.equal(MUTANT_RESIDUAL_BYTES, 67_108_864);
  // Round 5 D1: the bound is the prediction plus half the re-parse's
  // 134,217,728, which is 67,108,864, the mutant's own residual.
  assert.equal(UPPER_INVALID_BYTES, PREDICTION_BYTES + MUTANT_RESIDUAL_BYTES);
  assert.equal(CACHE_MIB, 512);
});


// Execute the unchanged private lifecycle functions with inert host stubs.
// No viewer, command, network request or measured HWM exists in these cases.
// `sourceOverride` compiles mutated runner source through the same harness,
// which is how the reverse-order mutant below is driven.
async function lifecycleHarness(mode, sourceOverride) {
  const requestedOrder = [];
  let valueSeen = false;
  let heldCalls = 0;
  const rawSource = sourceOverride ?? await readFile(
    new URL("../src/runners/viewer_auto_window_peak.mjs", import.meta.url), "utf8",
  );
  const source = rawSource.replace(/^import .*?;\n/gm, "").replace(/^export /gm, "") +
    "\nglobalThis.lifecycle = { measureCase, signalAllChildrenAndConfirmGone, consumeValue, consumeInspect };";
  let child;
  let killed = false;
  const signals = [];
  const rusage = Buffer.from(
    "123456 maximum resident set size\ntime: command terminated abnormally\n",
  );
  const deliver = () => {
    child.stderr.emit("data", rusage);
    child.emit("close", 1);
  };
  const context = {
    Buffer, Number, Math, String, Set, Date, JSON, Error, AggregateError,
    setTimeout, clearTimeout,
    process: {
      env: {},
      kill(pid, signal) {
        signals.push({ pid, signal });
        killed = true;
        if (mode === "early") queueMicrotask(() => {
          child.stderr.emit("data", rusage);
          child.emit("exit", 1);
          child.emit("close", 1);
        });
        if (mode === "late") queueMicrotask(() => {
          child.emit("exit", 1);
          setImmediate(deliver);
        });
        if (mode === "synchronous") {
          child.stderr.emit("data", rusage);
          child.emit("exit", 1);
          child.emit("close", 1);
        }
        if (mode === "order-control") {
          // The case must end the way the plan requires for the record to
          // complete, so deliver like the synchronous mode.
          child.stderr.emit("data", rusage);
          child.emit("exit", 1);
          child.emit("close", 1);
        }
      },
    },
    spawn() {
      child = new EventEmitter();
      child.pid = 100;
      child.stdout = new EventEmitter();
      child.stderr = new EventEmitter();
      queueMicrotask(() => {
        if (mode === "url-error") child.emit("error", new Error("wrapper failed"));
        else child.stdout.emit("data", "http://127.0.0.1:5207/");
      });
      return child;
    },
    execFile(command, _args, _options, callback) {
      if (command === "sysctl") return callback(null, "1");
      if (["pgrep-error", "url-error", "request-error"].includes(mode)) {
        return callback(Object.assign(new Error("pgrep execution failed"), { code: 2 }), "");
      }
      if (mode === "empty" || killed) {
        return callback(Object.assign(new Error("no matches"), { code: 1 }), "");
      }
      return callback(null, "123\n");
    },
    fetch: async () => {
      heldCalls += 1;
      return { status: 200, json: async () => (mode === "order-control" && heldCalls > 1
        ? // The census after the value: the completed decode's take-encoded
          // signature, the encoded file gone and one decoded frame held.
          { build: "release", budget: 536870912, used: 0, files: 0, frames: 1, inflight: 0 }
        : { build: "release", budget: 536870912, used: 0, files: 0, frames: 0, inflight: 0 }) };
    },
    holdFile: async () => {
      if (mode === "request-error") throw new Error("mock request failed");
      requestedOrder.push("file");
      return { id: "0-1", report: {} };
    },
    writeFile: async () => {},
    http: { request(options) {
      const request = new EventEmitter();
      request.setTimeout = () => {};
      request.destroy = () => {};
      request.end = () => queueMicrotask(() => {
        const response = new EventEmitter();
        response.statusCode = 200;
        response.headers = { "x-ocelli-source": "decoded" };
        let bodyText = options.path === "/inspect"
          ? '{"windowCenter":"","windowWidth":""}' : "{}";
        if (mode === "order-control") {
          requestedOrder.push(options.path.slice(1));
          if (options.path === "/value") {
            valueSeen = true;
          }
          if (options.path === "/inspect" && valueSeen) {
            // The fake viewer behaves like the product: a completed
            // single-frame decode removes the encoded bytes and keeps no
            // reply, so an inspect that arrives after the value is 410.
            response.statusCode = 410;
            response.headers = { "x-ocelli-error": "file-gone" };
            bodyText = "the file is no longer held by this process";
          }
        }
        request.emit("response", response);
        const [route, failure] = mode.split(":");
        if (options.path === `/${route}`) {
          if (failure === "error") {
            try {
              response.emit("error", new Error("mock response failed"));
            } catch {
              // Both response readers attach response.on("error") in the
              // runner, so a passing run reaches that listener and this
              // catch is unreachable. It only guards a regression that
              // drops the listener, where a listenerless "error" emission
              // would throw here instead of rejecting the request promise
              // under test.
            }
            return;
          }
          if (failure === "aborted" || failure === "close") {
            response.emit(failure);
            return;
          }
        }
        response.emit("data", Buffer.from(bodyText));
        response.emit("end");
      });
      return request;
    } },
  };
  vm.runInNewContext(source, context);
  return { ...context.lifecycle, signals, requestedOrder };
}

test("rusage collection waits for close, including late and already closed streams", async () => {
  for (const mode of ["early", "late", "synchronous"]) {
    const harness = await lifecycleHarness(mode);
    const result = await harness.measureCase({
      name: "no-window", filePath: "/fake", fileBytes: 1, binaryPath: "/fake",
      seenPids: new Set(), seenPidsPath: "/fake",
    });
    assert.equal(result.hwm, 123456, mode);
    assert.equal(result.terminatedAbnormally, true, mode);
  }
});

test("cleanup distinguishes confirmed no-match from inspection failure and retains owned pids", async () => {
  const empty = await lifecycleHarness("empty");
  assert.equal((await empty.signalAllChildrenAndConfirmGone(100)).length, 0);
  const broken = await lifecycleHarness("pgrep-error");
  await assert.rejects(
    broken.signalAllChildrenAndConfirmGone(100, [123]), /pgrep execution failed/,
  );
  assert.deepEqual(broken.signals, [{ pid: 123, signal: "SIGTERM" }]);
});

test("URL and measurement failures surface unconfirmed cleanup", async () => {
  for (const mode of ["url-error", "request-error"]) {
    const harness = await lifecycleHarness(mode);
    await assert.rejects(harness.measureCase({
      name: "no-window", filePath: "/fake", fileBytes: 1, binaryPath: "/fake",
      seenPids: new Set(), seenPidsPath: "/fake",
    }), /cleanup was not confirmed/);
  }
});

test("both response readers reject error, abort and close before end", async () => {
  for (const route of ["value", "inspect"]) {
    for (const failure of ["error", "aborted", "close"]) {
      const harness = await lifecycleHarness(`${route}:${failure}`);
      const read = route === "value" ? harness.consumeValue : harness.consumeInspect;
      let timer;
      try {
        await assert.rejects(Promise.race([
          read({ port: 5207, id: "0-1" }),
          new Promise((resolve) => { timer = setTimeout(() => resolve("pending"), 30); }),
        ]), /response.*(failed|aborted|closed)/);
      } finally {
        clearTimeout(timer);
      }
    }
  }
});

test("response failures reach measurement cleanup and signal its owned child", async () => {
  for (const route of ["value", "inspect"]) {
    const harness = await lifecycleHarness(`${route}:error`);
    let timer;
    try {
      await assert.rejects(Promise.race([
        harness.measureCase({
          name: "no-window", filePath: "/fake", fileBytes: 1, binaryPath: "/fake",
          seenPids: new Set(), seenPidsPath: "/fake",
        }),
        new Promise((resolve) => { timer = setTimeout(() => resolve("pending"), 30); }),
      ]), /mock response failed/);
      assert.deepEqual(harness.signals, [{ pid: 123, signal: "SIGTERM" }]);
    } finally {
      clearTimeout(timer);
    }
  }
});

test("the case inspects while held, and the reverse-order mutant turns red", async () => {
  // The approved measurement-sequence amendment, exercised through the
  // actual measureCase against a fake viewer that refuses an inspect after
  // the value exactly as the product does once take_encoded_if_ready drops
  // the encoded bytes of a classic single-frame file.
  const harness = await lifecycleHarness("order-control");
  const result = await harness.measureCase({
    name: "no-window", filePath: "/fake", fileBytes: 1, binaryPath: "/fake",
    seenPids: new Set(), seenPidsPath: "/fake",
  });
  assert.deepEqual(harness.requestedOrder, ["file", "inspect", "value"]);
  assert.equal(result.inspectHeldPost.status, 200);
  assert.deepEqual(
    { windowCenter: result.inspectHeldPost.windowCenter, windowWidth: result.inspectHeldPost.windowWidth },
    { windowCenter: "", windowWidth: "" },
  );
  assert.equal(result.valuePost.status, 200);
  assert.equal(result.valuePost.source, "decoded");
  assert.equal(result.heldAfter.files, 0);
  assert.equal(result.heldAfter.frames, 1);
  // The actual measureCase record passes every sequence criterion. The
  // record lacks the run()-level identity fields (equal lengths, binary
  // hash, padding shape), so only the sequence and census failures count.
  assert.deepEqual(
    caseValidityFailures(result).filter((failure) =>
      ["inspect", "value", "/held", "census"].some((word) => failure.includes(word)),
    ),
    [],
  );

  // The reverse-order mutant: the old post-value inspect, made by swapping
  // the two awaits in the runner's own source and compiled through the same
  // harness. The fake viewer refuses the late inspect, so the case record
  // fails the sequence criteria and the control is red.
  const approved =
    "    const inspectOutcome = await consumeInspect({ port, id: fileOutcome.id });\n" +
    "    const valueOutcome = await consumeValue({ port, id: fileOutcome.id });";
  const reversed =
    "    const valueOutcome = await consumeValue({ port, id: fileOutcome.id });\n" +
    "    const inspectOutcome = await consumeInspect({ port, id: fileOutcome.id });";
  const rawSource = await readFile(
    new URL("../src/runners/viewer_auto_window_peak.mjs", import.meta.url), "utf8",
  );
  assert.ok(rawSource.includes(approved), "the runner carries the approved order");
  const mutant = await lifecycleHarness("order-control", rawSource.replace(approved, reversed));
  const red = await mutant.measureCase({
    name: "no-window", filePath: "/fake", fileBytes: 1, binaryPath: "/fake",
    seenPids: new Set(), seenPidsPath: "/fake",
  });
  assert.deepEqual(mutant.requestedOrder, ["file", "value", "inspect"]);
  assert.equal(red.inspectHeldPost.status, 410);
  const failures = caseValidityFailures(red);
  assert.ok(
    failures.some((failure) => failure.includes("held did not answer 200")),
    `the mutant's late inspect must fail the 200 criterion: ${failures}`,
  );
});
