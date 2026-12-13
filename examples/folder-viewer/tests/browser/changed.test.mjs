// F-310 amendment, operator 2026-12-09. The 1 s bounds of F-224 AC17 are
// judged on the qualified host's profile only, and every other check holds
// on every profile.

import assert from "node:assert/strict";
import test from "node:test";

import { PROBE_FILES, PROBE_LIMIT_MS, QUALIFIED_TIMING_PROFILE, changedProblems, probePriorityProblems,
  queuedProbeProblems, timingPolicy } from "./changed.mjs";

const slow = PROBE_LIMIT_MS + 153.6;

test("the qualified profile is the Mac's equipped-native profile", () => {
  assert.equal(QUALIFIED_TIMING_PROFILE, "equipped-native");
  assert.equal(timingPolicy("equipped-native").qualified, true);
  for (const profile of ["portable", "equipped"]) assert.equal(timingPolicy(profile).qualified, false);
});

test("a slow probe fails on the qualified profile and is an observation elsewhere", () => {
  const probe = { reads: PROBE_FILES, bytes: PROBE_FILES, files: PROBE_FILES, peak: 1, ms: slow };
  const qualified = timingPolicy("equipped-native");
  assert(changedProblems({ probe }, qualified).some(line => line.includes(`took ${slow} ms`)));
  assert.deepEqual(qualified.observations, []);
  for (const profile of ["portable", "equipped"]) {
    const timing = timingPolicy(profile);
    assert(!changedProblems({ probe }, timing).some(line => line.includes("took")));
    assert.deepEqual(timing.observations, [`the probe of ${PROBE_FILES} files took ${slow} ms, not under ${PROBE_LIMIT_MS}`]);
  }
});

test("the read count and concurrency checks hold on every profile", () => {
  for (const profile of ["portable", "equipped", "equipped-native"]) {
    const timing = timingPolicy(profile);
    const problems = changedProblems({ probe: { reads: PROBE_FILES + 1, bytes: PROBE_FILES, files: PROBE_FILES,
      peak: 9, ms: 1 } }, timing);
    assert(problems.some(line => line.includes("reads for")), profile);
    assert(problems.some(line => line.includes("in flight is outside")), profile);
  }
});

test("the queued sweep's time is judged only on the qualified profile, its counts everywhere", () => {
  const seen = { readsBefore: 9, inFlightBefore: 1, reads: PROBE_FILES + 3, bytes: PROBE_FILES + 3, aReads: PROBE_FILES,
    bReads: 3, selectedToCompleteMs: slow, peak: 1,
    fault: "This file changed or was removed on disk after the folder was opened. Open the folder again to see it.",
    status: "2 series. 1 file of this series changed on disk after the folder was opened." };
  assert.equal(queuedProbeProblems(seen, timingPolicy("equipped-native")).length, 1);
  const portable = timingPolicy("portable");
  assert.deepEqual(queuedProbeProblems(seen, portable), []);
  assert.equal(portable.observations.length, 1);
  assert(queuedProbeProblems({ ...seen, bReads: 4 }, timingPolicy("portable")).some(line =>
    line.includes("exactly one complete sweep")));
});

test("a selection's completion time is judged only on the qualified profile", () => {
  const item = { reads: 3, bytes: 3, peak: 1, selected: 0, last: slow };
  const qualified = probePriorityProblems({ fast: item }, timingPolicy("equipped-native"));
  assert(qualified.some(line => line.startsWith("fast: selection-to-probe completion exceeds one second")));
  const portable = probePriorityProblems({ fast: item }, timingPolicy("portable"));
  assert(!portable.some(line => line.includes("exceeds one second")));
});
