// Subject viewer.auto_window_peak, F-277's instrument.
//
// One paired run per invocation: a windowed control case against a
// no-window case, one fresh release viewer process per case, each started
// under /usr/bin/time -l, each measured by one body-form POST /file, one
// POST /inspect by id while the encoded bytes are still held, then one
// POST /value through decode_for_value, serve.rs 2034, the decode that
// is the one /preview runs on a frame miss and no grey. The inspect runs
// before the value because a completed single-frame decode removes the
// encoded bytes through take_encoded_if_ready, held.rs 2207, and a classic
// single-frame file keeps no kept inspect reply, so a post-value /inspect
// by id is 410. This is the approved measurement-sequence amendment, root
// pass F-277-measurement-sequence-design-codex-pass-1, steps 1 to 5; the
// optional expected-410 confirmation inspect is omitted from measured
// cases. The recorded value
// is the no-window case's kernel high-water mark minus the windowed
// control's. On the base tree the no-window decode's auto branch is the
// only allocation difference between the two processes, the Stored vector
// of 268,435,456 bytes plus the pool of one of 4,194,304, predicted
// 272,629,760. On the changed tree the frame route materialises nothing
// proportional to the frame, so the difference collapses to the pool or
// below. Three paired runs per tree are taken and all three recorded, the
// run count fixed in advance by round 4 D1 of the F-277 plan; this runner
// takes ONE pair per invocation so each pair's record carries its own
// criteria and binary identity.
//
// The runner never samples. The kernel high-water mark of the child at
// exit is the figure, read from /usr/bin/time -l's stderr, which also
// carries the viewer's own stderr, so the line is matched by name and
// parsed exactly once after the child exits. Verified on the F-216 host
// class: the line is printed in bytes on darwin, it is printed for a child
// killed by SIGTERM, and /usr/bin/time neither forwards the signal nor
// prints when it is itself terminated, so the runner signals the viewer
// pid, found as the time child's pgrep -P result, and every exit path of
// the runner signals the viewer pid, never time's own pid, and confirms it
// is gone before reporting (round 4 S4). On a pgrep -P count other than
// one the runner signals every pgrep -P child of the time pid and confirms
// none remains before reporting (round 5 N6).
//
// A run that fails any validity criterion reports no figure: it throws
// after signalling the viewer, and the harness records the failure. The
// pure functions this module exports are the parser, the criteria checks,
// and the threshold arithmetic of the plan's rounds 4 and 5, so
// tools/bench/tests/viewer_auto_window_peak_test.mjs can exercise them
// without a child, without a browser and without a GPU.

import { Buffer } from "node:buffer";
import { spawn, execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { mkdir, open, readFile, writeFile, stat, rm } from "node:fs/promises";
import http from "node:http";
import { join } from "node:path";

import { holdFile } from "./viewer_colour_frame.mjs";
import { ensureViewerBinary, filledPixels, mono16Part10 } from "../viewer_work.mjs";

export const id = "viewer.auto_window_peak";

/** One MiB, for the 512 MiB child budget and the byte figures. */
const MIB = 1024 * 1024;

/** The explicit child budget every case starts with, asserted against /held. */
export const CACHE_MIB = 512;

/** 8192 squared, the largest admitted frame, MAX_PIXELS in preview.rs. */
export const FRAME_PIXELS = 8192 * 8192;

/** The pinned stored value of every pixel, viewer_work.mjs's STORED. */
export const STORED_VALUE = 50;

/** The base tree's predicted difference, the Stored vector plus the pool. */
export const PREDICTION_BYTES = 272_629_760;

/** The vector alone, AC1's floor for every base run. */
export const FLOOR_BYTES = 268_435_456;

/** The pool of one, 2^20 f32 values, the changed tree's residual term. */
export const POOL_BYTES = 4_194_304;

/** The named mutant's residual, one byte per pixel at 8192 squared. */
export const MUTANT_RESIDUAL_BYTES = 67_108_864;

/** A base difference at or above this is invalid, round 5 D1. */
export const UPPER_INVALID_BYTES = 339_738_624;

/** The pinned Data Set Trailing Padding element's full length, 36 bytes. */
export const PADDING_ELEMENT_BYTES = 36;

/**
 * The integer on the `maximum resident set size` line, in bytes on darwin,
 * parsed exactly once. The stderr also carries the viewer's own lines and
 * darwin's `peak memory footprint` line, so the match is by name and any
 * count other than one is a refusal, not a first-match read.
 */
export function parseHighWaterMark(stderrText) {
  const lines = String(stderrText)
    .split("\n")
    .filter((line) => line.includes("maximum resident set size"));
  if (lines.length !== 1) {
    throw new Error(
      `expected exactly one maximum resident set size line, found ${lines.length}`,
    );
  }
  const match = /(\d+)/.exec(lines[0]);
  if (match === null) {
    throw new Error(`no integer on the high-water-mark line: ${lines[0]}`);
  }
  return Number(match[1]);
}

/**
 * Whether the child ended by the runner's SIGTERM: /usr/bin/time prints its
 * `command terminated abnormally` line when the child it wrapped died by a
 * signal, and prints no figures at all when it is itself terminated. A case
 * whose stderr lacks the line did not end the way the plan requires.
 */
export function sawTerminatedAbnormally(stderrText) {
  return String(stderrText).includes("command terminated abnormally");
}

/**
 * Whether the last 36 bytes of `bytes` are the pinned Data Set Trailing
 * Padding element: explicit VR little endian, tag FFFC,FFFC, VR OB, 2
 * reserved zero bytes, a 4-byte length of 24, and 24 zero bytes of payload.
 */
export function isPinnedTrailingPadding(bytes) {
  if (bytes.length < PADDING_ELEMENT_BYTES) return false;
  const element = bytes.subarray(bytes.length - PADDING_ELEMENT_BYTES);
  return (
    element[0] === 0xfc &&
    element[1] === 0xff &&
    element[2] === 0xfc &&
    element[3] === 0xff &&
    element[4] === 0x4f &&
    element[5] === 0x42 &&
    element[6] === 0 &&
    element[7] === 0 &&
    element.readUInt32LE(8) === 24 &&
    element.subarray(12).every((one) => one === 0)
  );
}

/**
 * The `windowCenter` and `windowWidth` values of one inspect reply, parsed
 * from the JSON text. The fields are JSON strings, empty when the file
 * stores no window, so a substring test cannot tell 40 from 400.
 */
export function inspectWindows(inspectText) {
  const field = (name) => {
    const marker = `"${name}":`;
    const start = inspectText.indexOf(marker);
    if (start === -1) return null;
    const open = inspectText.indexOf('"', start + marker.length);
    if (open === -1) return null;
    const close = inspectText.indexOf('"', open + 1);
    if (close === -1) return null;
    return inspectText.slice(open + 1, close);
  };
  return { windowCenter: field("windowCenter"), windowWidth: field("windowWidth") };
}

/**
 * The base tree's diagnosis over its three recorded differences, round 4
 * D1 with round 5 D1's fixed bound. `slack` is the largest absolute
 * deviation from the prediction, `spread` the max minus the min, and
 * `earlyResolution` the step 1 check `2 * slack + 2 * spread < 67108864`,
 * which uses the base spread alone because the changed tree's runs do not
 * exist yet. A base difference at or above 339,738,624 is invalid and goes
 * back to the coordinator, and so does a base run under the floor.
 */
export function baseDiagnosis(differences) {
  if (!Array.isArray(differences) || differences.length !== 3) {
    throw new Error("the base tree's diagnosis needs exactly three differences");
  }
  const slack = Math.max(
    ...differences.map((difference) => Math.abs(difference - PREDICTION_BYTES)),
  );
  const spread = Math.max(...differences) - Math.min(...differences);
  return {
    slack,
    spread,
    floorMet: differences.every((difference) => difference >= FLOOR_BYTES),
    upperBoundInvalid: differences.some((difference) => difference >= UPPER_INVALID_BYTES),
    earlyResolution: 2 * slack + 2 * spread < MUTANT_RESIDUAL_BYTES,
  };
}

/**
 * The step 7 verdict over the two trees' three differences each. `s` is
 * fixed from the base runs before the run it judges, `sigma` is the larger
 * of the two spreads and includes the judged tree's spread, and the
 * resolution re-check `2 * s + 2 * sigma < 67108864` runs before any AC2
 * verdict: when it fails the arithmetic goes back to the coordinator and
 * there is no verdict. The changed tree passes when every changed
 * difference is at most 4,194,304 + s + sigma.
 */
export function changedTreeVerdict(baseDifferences, changedDifferences) {
  if (!Array.isArray(changedDifferences) || changedDifferences.length !== 3) {
    throw new Error("the changed tree's verdict needs exactly three differences");
  }
  const base = baseDiagnosis(baseDifferences);
  if (!base.floorMet || base.upperBoundInvalid || !base.earlyResolution) {
    return {
      slack: base.slack,
      verdict: "coordinator",
      reason: "the base observations did not satisfy AC1's fixed validity bounds",
    };
  }
  const changedSpread = Math.max(...changedDifferences) - Math.min(...changedDifferences);
  const sigma = Math.max(base.spread, changedSpread);
  const threshold = POOL_BYTES + base.slack + sigma;
  const resolution = 2 * base.slack + 2 * sigma < MUTANT_RESIDUAL_BYTES;
  if (!resolution) {
    return {
      slack: base.slack,
      sigma,
      threshold,
      resolution,
      verdict: "coordinator",
      reason:
        "2 * s + 2 * sigma reached 67108864, so the named one-byte-per-pixel " +
        "mutant is not resolved and the numbers go back to the coordinator",
    };
  }
  return {
    slack: base.slack,
    sigma,
    threshold,
    resolution,
    verdict: changedDifferences.every((difference) => difference <= threshold)
      ? "pass"
      : "fail",
  };
}

/**
 * Whether the named mutant is rejected at the changed tree: a residual of
 * 67,108,864 bytes and more must land above the AC2 threshold. A residual
 * at or below the threshold is inside the slack the instrument already
 * carries, and the mutant would survive it.
 */
export function mutantRejected(mutantDifference, slack, sigma) {
  return mutantDifference > POOL_BYTES + slack + sigma;
}

/**
 * The mechanical validity criteria of one recorded case, each fixed in
 * advance. Returns the list of failed criteria, empty when the case is
 * valid, so the test file can feed a broken case and name the failure.
 */
export function caseValidityFailures(one) {
  const failures = [];
  const push = (name) => failures.push(name);
  if (!one.files?.equalLengths) push("the two files' byte lengths are not equal");
  if (one.binary?.path === undefined || one.binary?.sha256 === undefined) {
    push("the binary identity is not recorded");
  }
  if (one.reportedBuild !== "release") push("the viewer did not report the release build");
  if (one.pressure?.before !== "1" || one.pressure?.after !== "1") {
    push("kern.memorystatus_vm_pressure_level was not 1 before and after the case");
  }
  if (one.pgrep?.count !== 1) push("pgrep -P did not return exactly one pid");
  if (one.pgrep?.pidIsNew !== true) {
    push("the viewer pid was not new among the session's cases");
  }
  const heldBefore = one.heldBefore;
  if (
    heldBefore?.status !== 200 ||
    heldBefore?.files !== 0 ||
    heldBefore?.frames !== 0 ||
    heldBefore?.used !== 0 ||
    heldBefore?.inflight !== 0
  ) {
    push("GET /held before the /file post was not an empty census");
  }
  if (heldBefore?.budget !== CACHE_MIB * MIB) {
    push("the /held budget did not agree with OCELLI_CACHE_MIB=512");
  }
  if (one.filePost?.status !== 200) push("the /file post did not answer 200");
  if (one.filePost?.heldFlag !== "1") push("the /file post did not answer X-Ocelli-Held: 1");
  if (one.valuePost?.status !== 200) push("the /value post did not answer 200");
  if (one.valuePost?.source !== "decoded") {
    push("the /value post did not answer X-Ocelli-Source: decoded");
  }
  if (one.inspectHeldPost?.status !== 200) {
    push("the inspect-by-id post while the encoded bytes were held did not answer 200");
  }
  const expected =
    one.name === "no-window"
      ? { windowCenter: "", windowWidth: "" }
      : { windowCenter: "40", windowWidth: "400" };
  if (
    one.inspectHeldPost?.windowCenter !== expected.windowCenter ||
    one.inspectHeldPost?.windowWidth !== expected.windowWidth
  ) {
    push("the inspect-by-id post did not answer the case's own window fields");
  }
  if (one.heldAfter?.status !== 200) push("the last GET /held did not answer");
  if (one.heldAfter?.budget !== CACHE_MIB * MIB) {
    push("the last /held budget did not agree with OCELLI_CACHE_MIB=512");
  }
  // The completed decode's take-encoded signature, checked from the
  // observed census, never assumed: the encoded file is gone and the
  // decoded frame is held.
  if (one.heldAfter?.files !== 0 || one.heldAfter?.frames !== 1) {
    push("the last /held census is not the completed decode's files 0 frames 1 take-encoded signature");
  }
  if (one.stoppedByRunner !== true) push("the child did not end by the runner's SIGTERM");
  if (one.terminatedAbnormally !== true) {
    push("time's command terminated abnormally line is missing");
  }
  if (typeof one.hwm !== "number" || !Number.isFinite(one.hwm) || one.hwm <= 0) {
    push("the high-water mark is not a parsed positive figure");
  }
  if (one.hwmParsedOnce !== true) {
    push("the high-water-mark line was not parsed exactly once");
  }
  if (one.paddingShape !== true) {
    push("the no-window file's trailing padding element does not have the pinned shape");
  }
  return failures;
}

/** Throw when the recorded case fails any criterion. */
export function assertCaseValidity(one) {
  const failures = caseValidityFailures(one);
  if (failures.length > 0) {
    throw new Error(
      `the ${one.name} case failed its validity criteria: ${failures.join("; ")}`,
    );
  }
}

async function sha256File(path) {
  return new Promise((resolve, reject) => {
    const hash = createHash("sha256");
    const stream = createReadStream(path);
    stream.on("data", (chunk) => hash.update(chunk));
    stream.on("error", reject);
    stream.on("end", () => resolve(hash.digest("hex")));
  });
}

/**
 * One external command's trimmed stdout. `pgrep` exits 1 with no output
 * when nothing matches, which is the confirmed-gone state, so that exit is
 * an empty string and not a rejection.
 */
function execFileText(command, args) {
  return new Promise((resolve, reject) => {
    execFile(command, args, { encoding: "utf8" }, (error, stdout) => {
      if (error && error.code === 1 && String(stdout).trim() === "") {
        resolve("");
        return;
      }
      if (error) {
        reject(error);
        return;
      }
      resolve(String(stdout).trim());
    });
  });
}

/** `sysctl -n kern.memorystatus_vm_pressure_level`, or null off darwin. */
async function pressureLevel() {
  try {
    return await execFileText("sysctl", ["-n", "kern.memorystatus_vm_pressure_level"]);
  } catch {
    return null;
  }
}

/** The pids `pgrep -P` prints for a parent, as numbers. */
async function childPids(parentPid) {
  const text = await execFileText("pgrep", ["-P", String(parentPid)]);
  if (text === "") return [];
  return text
    .split("\n")
    .map((line) => Number(line.trim()))
    .filter((pid) => Number.isFinite(pid) && pid > 0);
}

/**
 * Signal every pgrep -P child of the time pid, then confirm none remains,
 * before any report. SIGTERM first, SIGKILL after five seconds, the
 * stopViewer shape over the wrapper's children.
 */
async function signalAllChildrenAndConfirmGone(timePid, knownPids = []) {
  const signalled = [];
  const owned = new Set(knownPids);
  let inspectionError;
  try {
    for (const pid of await childPids(timePid)) owned.add(pid);
  } catch (error) {
    inspectionError = error;
  }
  for (const pid of owned) {
    signalled.push(pid);
    try {
      process.kill(pid, "SIGTERM");
    } catch (error) {
      if (error.code !== "ESRCH") throw error;
    }
  }
  if (inspectionError) throw inspectionError;
  const deadline = Date.now() + 5000;
  for (;;) {
    const left = await childPids(timePid);
    if (left.length === 0) return signalled;
    if (Date.now() > deadline) {
      for (const pid of left) {
        try {
          process.kill(pid, "SIGKILL");
        } catch (error) {
          if (error.code !== "ESRCH") throw error;
        }
      }
      const final = await childPids(timePid);
      if (final.length === 0) return signalled;
      throw new Error(`the viewer children ${final.join(", ")} did not end`);
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
}

async function getJson(url) {
  const response = await fetch(url);
  const body = await response.json();
  return { status: response.status, body };
}

/**
 * The URL wait startViewer performs, over the /usr/bin/time wrapper: the
 * URL arrives on the child's stdout through time, the reserved ports are
 * refused, and every exit path signals the viewer pid, never time's own,
 * and confirms it is gone before rejecting.
 */
function waitForUrl(timeProcess, timePid, timeoutMs = 20_000) {
  return new Promise((resolve, reject) => {
    let buffer = "";
    let settled = false;
    const stopAndReject = (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      signalAllChildrenAndConfirmGone(timePid)
        .then(
          () => reject(error),
          (cleanupError) => reject(new AggregateError(
            [error, cleanupError], "URL wait failed and viewer cleanup was not confirmed",
          )),
        );
    };
    const timer = setTimeout(() => {
      stopAndReject(new Error(`the viewer did not print a URL: ${buffer}`));
    }, timeoutMs);
    timeProcess.stdout.on("data", (chunk) => {
      buffer += chunk.toString("utf8");
      const found = buffer.match(/http:\/\/127\.0\.0\.1:(\d+)\//);
      if (!found || settled) return;
      const port = Number(found[1]);
      if (port === 8742 || port === 8765) {
        stopAndReject(new Error("the viewer bound a reserved port"));
        return;
      }
      settled = true;
      clearTimeout(timer);
      resolve({ url: found[0], port });
    });
    timeProcess.on("exit", (code) => {
      stopAndReject(new Error(`the viewer exited ${code} before printing a URL`));
    });
    timeProcess.on("error", stopAndReject);
  });
}

/** POST /value naming the held id, with X-Ocelli-Points 1,1 and no body. */
function consumeValue({ port, id }) {
  return new Promise((resolve, reject) => {
    const request = http.request({
      host: "127.0.0.1",
      port,
      path: "/value",
      method: "POST",
      headers: { "X-Ocelli-File": id, "X-Ocelli-Points": "1,1", "Content-Length": "0" },
    });
    let settled = false;
    const finish = (error, outcome) => {
      if (settled) return;
      settled = true;
      if (error) {
        request.destroy();
        reject(error);
      } else {
        resolve(outcome);
      }
    };
    request.setTimeout(10 * 60 * 1000, () =>
      finish(new Error("the /value post made no progress for 10 minutes")),
    );
    request.on("error", (error) => finish(error));
    request.on("response", (response) => {
      const chunks = [];
      let ended = false;
      response.on("error", (error) => finish(error));
      response.once("aborted", () => finish(new Error("the /value response aborted")));
      response.once("close", () => {
        if (!ended) finish(new Error("the /value response closed before end"));
      });
      response.on("data", (chunk) => chunks.push(chunk));
      response.once("end", () => {
        ended = true;
        finish(null, {
          status: response.statusCode,
          headers: response.headers,
          body: Buffer.concat(chunks).toString("utf8"),
        });
      });
    });
    request.end();
  });
}

/** POST /inspect by id, with no body, capturing the reply text. */
function consumeInspect({ port, id }) {
  return new Promise((resolve, reject) => {
    const request = http.request({
      host: "127.0.0.1",
      port,
      path: "/inspect",
      method: "POST",
      headers: { "X-Ocelli-File": id, "Content-Length": "0" },
    });
    let settled = false;
    const finish = (error, outcome) => {
      if (settled) return;
      settled = true;
      if (error) {
        request.destroy();
        reject(error);
      } else {
        resolve(outcome);
      }
    };
    request.setTimeout(10 * 60 * 1000, () =>
      finish(new Error("the /inspect post made no progress for 10 minutes")),
    );
    request.on("error", (error) => finish(error));
    request.on("response", (response) => {
      const chunks = [];
      let ended = false;
      response.on("error", (error) => finish(error));
      response.once("aborted", () => finish(new Error("the /inspect response aborted")));
      response.once("close", () => {
        if (!ended) finish(new Error("the /inspect response closed before end"));
      });
      response.on("data", (chunk) => chunks.push(chunk));
      response.once("end", () => {
        ended = true;
        finish(null, {
          status: response.statusCode,
          headers: response.headers,
          body: Buffer.concat(chunks).toString("utf8"),
        });
      });
    });
    request.end();
  });
}

/**
 * Write the two case files of one paired run: the windowed control with
 * Window Center 40 and Window Width 400 LINEAR, and the no-window file
 * padded to the control's exact byte length with the pinned Data Set
 * Trailing Padding element after its Pixel Data. Both are 8192 by 8192
 * MONOCHROME2 16-bit Explicit VR Little Endian Part 10, slope 1 and
 * intercept 0, pixels filledPixels(67108864, 50), no Pixel Padding Value.
 * The 36 bytes the two window elements and the VOI function span are the
 * padding element's exact length, so the two files' byte lengths are equal.
 */
export async function writeCaseFiles(controlPath, noWindowPath) {
  const pixels = filledPixels(FRAME_PIXELS, STORED_VALUE);
  const shared = {
    rows: 8192,
    columns: 8192,
    sopClass: "1.2.840.10008.5.1.4.1.1.2",
    sopUid: "2.25.277000000000000000000000000000001",
    seriesUid: "2.25.277000000000000000000000000000000",
    modality: "CT",
    instanceNumber: "1",
    pixels,
    signed: false,
    slope: "1",
  };
  await writeFile(controlPath, mono16Part10({ ...shared, window: ["40", "400"] }));
  const noWindow = mono16Part10({ ...shared, window: null });
  const padding = Buffer.alloc(PADDING_ELEMENT_BYTES);
  padding.writeUInt16LE(0xfffc, 0);
  padding.writeUInt16LE(0xfffc, 2);
  padding.write("OB", 4, "ascii");
  padding.writeUInt32LE(24, 8);
  await writeFile(noWindowPath, Buffer.concat([noWindow, padding]));
}

async function persistSeenPids(path, seenPids) {
  await writeFile(path, `${JSON.stringify([...seenPids], null, 2)}\n`);
}

/**
 * One case of the pair. Starts one fresh viewer child under
 * /usr/bin/time -l, takes it through the decode-only route, stops it by
 * SIGTERM at the viewer pid, and returns the recorded case with its kernel
 * high-water mark. Every exit path, including the pgrep count other than
 * one, signals the viewer and confirms it is gone before reporting.
 */
async function measureCase({ name, filePath, fileBytes, binaryPath, seenPids, seenPidsPath }) {
  const pressureBefore = await pressureLevel();
  const timeProcess = spawn("/usr/bin/time", ["-l", binaryPath], {
    env: { ...process.env, OCELLI_PORT: "0", OCELLI_CACHE_MIB: String(CACHE_MIB) },
    stdio: ["ignore", "pipe", "pipe"],
  });
  const timePid = timeProcess.pid;
  // Install terminal listeners before any await. close follows stdio
  // drainage, whereas exit can arrive before the last rusage bytes.
  const finished = new Promise((resolve) => {
    timeProcess.once("close", (code, signal) => resolve({ code, signal }));
    timeProcess.once("error", (error) => resolve({ error }));
  });
  let ownedPids = [];
  let stderrText = "";
  timeProcess.stderr.on("data", (chunk) => {
    stderrText += chunk.toString("utf8");
  });
  try {
    const { url, port } = await waitForUrl(timeProcess, timePid);
    const heldBefore = await getJson(`${url}held`);
    const fileOutcome = await holdFile({
      port,
      bodyPath: filePath,
      bodyLength: fileBytes,
    });
    // The approved amendment's step 3: inspect by id while the encoded
    // bytes are still held, before the value completes the decode.
    const inspectOutcome = await consumeInspect({ port, id: fileOutcome.id });
    const valueOutcome = await consumeValue({ port, id: fileOutcome.id });
    const heldAfter = await getJson(`${url}held`);

    const pidOutput = await execFileText("pgrep", ["-P", String(timePid)]);
    const pids = pidOutput
      .split("\n")
      .map((line) => Number(line.trim()))
      .filter((pid) => Number.isFinite(pid) && pid > 0);
    ownedPids = pids;
    if (pids.length !== 1) {
      await signalAllChildrenAndConfirmGone(timePid, ownedPids);
      throw new Error(
        `pgrep -P returned ${pids.length} pids for the time child (${pidOutput}); ` +
          "signalled every child and confirmed none remains",
      );
    }
    const viewerPid = pids[0];
    const pidIsNew = !seenPids.has(viewerPid);
    seenPids.add(viewerPid);
    await persistSeenPids(seenPidsPath, seenPids);

    process.kill(viewerPid, "SIGTERM");
    const terminal = await finished;
    if (terminal.error) throw terminal.error;
    const pressureAfter = await pressureLevel();
    const hwm = parseHighWaterMark(stderrText);
    return {
      name,
      binary: { path: binaryPath },
      reportedBuild: heldBefore.body?.build ?? null,
      pressure: { before: pressureBefore, after: pressureAfter },
      pgrep: { raw: pidOutput, count: pids.length, pidIsNew, viewerPid },
      heldBefore: {
        status: heldBefore.status,
        used: heldBefore.body?.used ?? null,
        files: heldBefore.body?.files ?? null,
        frames: heldBefore.body?.frames ?? null,
        inflight: heldBefore.body?.inflight ?? null,
        budget: heldBefore.body?.budget ?? null,
      },
      filePost: {
        status: 200,
        heldFlag: "1",
        id: fileOutcome.id,
        report: fileOutcome.report,
      },
      valuePost: {
        status: valueOutcome.status,
        source: valueOutcome.headers["x-ocelli-source"] ?? null,
      },
      inspectHeldPost: {
        status: inspectOutcome.status,
        ...inspectWindows(inspectOutcome.body),
      },
      heldAfter: {
        status: heldAfter.status,
        used: heldAfter.body?.used ?? null,
        files: heldAfter.body?.files ?? null,
        frames: heldAfter.body?.frames ?? null,
        inflight: heldAfter.body?.inflight ?? null,
        budget: heldAfter.body?.budget ?? null,
      },
      stoppedByRunner: true,
      terminatedAbnormally: sawTerminatedAbnormally(stderrText),
      stderr: stderrText,
      hwm,
      hwmParsedOnce: true,
    };
  } catch (error) {
    try {
      await signalAllChildrenAndConfirmGone(timePid, ownedPids);
    } catch (cleanupError) {
      throw new AggregateError(
        [error, cleanupError], "Measurement failed and viewer cleanup was not confirmed",
      );
    }
    throw error;
  }
}

/**
 * One paired run. The value is the no-window case's high-water mark minus
 * the windowed control's; the detail carries both cases' records, the
 * binary identity and the pair's diagnosis against the base-tree figures.
 * The two files' byte lengths are asserted before any child starts, and
 * the no-window file's trailing padding element is checked for the pinned
 * shape there too.
 */
export async function run({ outDir, build }) {
  const binaryPath = await ensureViewerBinary("release", build);
  const binarySha256 = await sha256File(binaryPath);
  const runDir = join(outDir, "auto_window_peak");
  await mkdir(runDir, { recursive: true });
  const controlPath = join(runDir, "windowed-control.part10");
  const noWindowPath = join(runDir, "no-window.part10");
  await writeCaseFiles(controlPath, noWindowPath);

  const controlStat = await stat(controlPath);
  const noWindowStat = await stat(noWindowPath);
  const equalLengths = controlStat.size === noWindowStat.size;
  if (!equalLengths) {
    throw new Error(
      `the case files' byte lengths differ: control ${controlStat.size}, ` +
        `no-window ${noWindowStat.size}`,
    );
  }
  const noWindowTail = Buffer.alloc(PADDING_ELEMENT_BYTES);
  const handle = await open(noWindowPath, "r");
  try {
    await handle.read(
      noWindowTail,
      0,
      PADDING_ELEMENT_BYTES,
      noWindowStat.size - PADDING_ELEMENT_BYTES,
    );
  } finally {
    await handle.close();
  }
  const paddingShape = isPinnedTrailingPadding(noWindowTail);
  if (!paddingShape) {
    throw new Error(
      "the no-window file's trailing padding element does not have the pinned shape",
    );
  }

  const seenPidsPath = join(runDir, "seen-pids.json");
  const seenPids = new Set();
  try {
    const text = await readFile(seenPidsPath, "utf8");
    for (const pid of JSON.parse(text)) seenPids.add(pid);
  } catch {
    // First session on this host, or the state was cleaned.
  }

  const control = await measureCase({
    name: "windowed",
    filePath: controlPath,
    fileBytes: controlStat.size,
    binaryPath,
    seenPids,
    seenPidsPath,
  });
  const noWindow = await measureCase({
    name: "no-window",
    filePath: noWindowPath,
    fileBytes: noWindowStat.size,
    binaryPath,
    seenPids,
    seenPidsPath,
  });
  for (const one of [control, noWindow]) {
    one.files = { equalLengths };
    one.binary.sha256 = binarySha256;
    one.paddingShape = one.name === "no-window" ? paddingShape : true;
    assertCaseValidity(one);
  }
  const difference = noWindow.hwm - control.hwm;
  // The figures are recorded; the 268 MiB of inputs are not needed again.
  await rm(controlPath, { force: true });
  await rm(noWindowPath, { force: true });
  return {
    value: difference,
    detail: {
      difference,
      predictionDelta: difference - PREDICTION_BYTES,
      control: { hwm: control.hwm, stderr: control.stderr },
      noWindow: { hwm: noWindow.hwm, stderr: noWindow.stderr },
      binary: { path: binaryPath, sha256: binarySha256 },
      cases: [control, noWindow],
    },
  };
}
