// F-310 AC3, AC4 and AC5. The expected rows and sentences are typed from the
// state table in .claude/plans/F-310-design.md, not read off the module.
import assert from "node:assert/strict";
import { chmod, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { decideNativeVideo, parseNativeVideoReport, resolveNativeVideo, verifyNativeVideoHosts }
  from "./native-video-capability.mjs";

const table = { schema: "ocelli-native-video-hosts-v1", hosts: { darwin: "videotoolbox", linux: "none", win32: "none" } };
const schema = "ocelli-native-video-capability-v1";
const macLine = { schema, backend: "videotoolbox", registered: true, primed: true };
const noneLine = { schema, backend: "none", registered: false, primed: null };

test("the shipped host table is the plan's three rows", async () => {
  const shipped = JSON.parse(await readFile(new URL("./native-video-hosts.json", import.meta.url), "utf8"));
  assert.deepEqual(shipped, table);
  assert.deepEqual(verifyNativeVideoHosts(shipped), table.hosts);
});

test("darwin with a primed VideoToolbox is available and runs equipped-native", () => {
  assert.deepEqual(decideNativeVideo({ host: "darwin", report: macLine, table }), {
    host: "darwin", expected: "videotoolbox", backend: "videotoolbox", registered: true, primed: true,
    state: "available", reason: null, profile: "equipped-native",
  });
});

for (const host of ["linux", "win32"]) {
  test(`${host} with no backend is unavailable by name and runs equipped`, () => {
    assert.deepEqual(decideNativeVideo({ host, report: noneLine, table }), {
      host, expected: "none", backend: "none", registered: false, primed: null,
      state: "unavailable", reason: `no-backend-declared-for-${host}`, profile: "equipped",
    });
  });

  test(`${host} refuses a viewer that claims VideoToolbox`, () => {
    assert.throws(() => decideNativeVideo({ host, report: macLine, table }),
      { message: `host ${host} declares no native video backend, the viewer reports videotoolbox` });
  });
}

test("darwin refuses a viewer with no backend rather than downgrading", () => {
  assert.throws(() => decideNativeVideo({ host: "darwin", report: noneLine, table }),
    { message: "host darwin requires the videotoolbox native video backend, the viewer reports none" });
});

test("darwin refuses a compiled backend that did not register", () => {
  const report = { schema, backend: "videotoolbox", registered: false, primed: null };
  assert.throws(() => decideNativeVideo({ host: "darwin", report, table }),
    { message: "host darwin requires the videotoolbox native video backend, the viewer reports none" });
});

test("darwin refuses a registered backend that did not decode the priming clip", () => {
  const report = { ...macLine, primed: false };
  assert.throws(() => decideNativeVideo({ host: "darwin", report, table }),
    { message: "videotoolbox is compiled but did not decode the priming clip" });
});

test("a host the table does not name is refused", () => {
  assert.throws(() => decideNativeVideo({ host: "freebsd", report: noneLine, table }),
    { message: "no native video declaration for host freebsd" });
});

test("the report schema is closed and internally consistent", () => {
  assert.deepEqual(parseNativeVideoReport(JSON.stringify(noneLine) + "\n"), noneLine);
  for (const text of [
    "",
    JSON.stringify(noneLine) + "\n" + JSON.stringify(noneLine) + "\n",
    JSON.stringify({ ...noneLine, extra: 1 }) + "\n",
    JSON.stringify({ ...noneLine, schema: "ocelli-native-video-capability-v2" }) + "\n",
    JSON.stringify({ ...noneLine, backend: "mediafoundation" }) + "\n",
    JSON.stringify({ ...noneLine, registered: true, primed: true }) + "\n",
    JSON.stringify({ ...macLine, primed: null }) + "\n",
    JSON.stringify({ ...noneLine, primed: false }) + "\n",
  ]) {
    assert.throws(() => parseNativeVideoReport(text), { message: /^malformed native video capability report/u }, text);
  }
});

test("the host table schema is closed", () => {
  for (const bad of [
    { ...table, schema: "ocelli-native-video-hosts-v2" },
    { ...table, extra: true },
    { schema: table.schema, hosts: { ...table.hosts, linux: "vaapi" } },
    { schema: table.schema, hosts: [] },
  ]) {
    assert.throws(() => verifyNativeVideoHosts(bad), { message: /^malformed native video host table/u });
  }
});

async function stubViewer(line) {
  const directory = await mkdtemp(join(tmpdir(), "ocelli-f310-stub-"));
  const path = join(directory, "viewer");
  await writeFile(path, `#!/bin/sh\n[ "$#" -eq 1 ] && [ "$1" = --native-video-capability ] || exit 2\nprintf '%s\\n' '${line}'\n`);
  await chmod(path, 0o755);
  return { directory, path };
}

test("resolveNativeVideo runs the binary and seals its digest into the record", async () => {
  const stub = await stubViewer(JSON.stringify(noneLine));
  try {
    const record = resolveNativeVideo(stub.path, { host: "linux" });
    assert.equal(record.schema, "ocelli-native-video-record-v1");
    assert.match(record.binarySha256, /^[0-9a-f]{64}$/u);
    assert.deepEqual({ ...record, binarySha256: "x" }, {
      schema: "ocelli-native-video-record-v1", host: "linux", expected: "none", backend: "none", registered: false,
      primed: null, state: "unavailable", reason: "no-backend-declared-for-linux", profile: "equipped",
      binarySha256: "x", invocations: ["video/native-scrubber"],
      cases: ["video_h264_mp4", "video_h264_ts", "video_hevc_main_mp4", "video_hevc_main_ts"],
    });
  } finally { await rm(stub.directory, { recursive: true, force: true }); }
});

test("AC4: a Linux host whose viewer claims VideoToolbox is refused by the host table", async () => {
  const stub = await stubViewer(JSON.stringify(macLine));
  try {
    assert.throws(() => resolveNativeVideo(stub.path, { host: "linux" }),
      { message: "host linux declares no native video backend, the viewer reports videotoolbox" });
  } finally { await rm(stub.directory, { recursive: true, force: true }); }
});

test("AC5: a darwin host whose viewer has no backend is refused, never run as equipped", async () => {
  const stub = await stubViewer(JSON.stringify(noneLine));
  try {
    assert.throws(() => resolveNativeVideo(stub.path, { host: "darwin" }),
      { message: "host darwin requires the videotoolbox native video backend, the viewer reports none" });
  } finally { await rm(stub.directory, { recursive: true, force: true }); }
});
