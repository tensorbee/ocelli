// F-310. Native video is a per-host capability, observed from the built
// folder viewer and compared with what native-video-hosts.json says the host
// must have. No environment variable can add a backend: the record is only
// ever produced by running the binary whose digest it carries.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, realpathSync } from "node:fs";
import { pathToFileURL } from "node:url";

export const nativeVideoRecordSchema = "ocelli-native-video-record-v1";
const reportSchema = "ocelli-native-video-capability-v1";
const hostsSchema = "ocelli-native-video-hosts-v1";
const backends = new Set(["videotoolbox", "vaapi", "none"]);
// The equipped-native command and its four approved cases, the ones a host
// without the backend does not run. standing-capture.py's NATIVE and
// NATIVE_NAMES name the same five strings.
export const nativeVideoInvocations = Object.freeze(["video/native-scrubber"]);
export const nativeVideoCaseNames = Object.freeze(
  ["video_h264_mp4", "video_h264_ts", "video_hevc_main_mp4", "video_hevc_main_ts"]);
const hostsTable = new URL("./native-video-hosts.json", import.meta.url);

const closed = (value, keys) => value !== null && typeof value === "object" && !Array.isArray(value) &&
  Object.keys(value).sort().join() === [...keys].sort().join();

export function verifyNativeVideoHosts(table) {
  const valid = closed(table, ["schema", "hosts"]) && table.schema === hostsSchema &&
    table.hosts !== null && typeof table.hosts === "object" && !Array.isArray(table.hosts) &&
    Object.values(table.hosts).every(backend => backends.has(backend));
  if (!valid) throw new Error("malformed native video host table");
  return table.hosts;
}

export function parseNativeVideoReport(text) {
  const lines = typeof text === "string" && text.endsWith("\n") ? text.slice(0, -1).split("\n") : [];
  let report;
  try { report = lines.length === 1 ? JSON.parse(lines[0]) : undefined; } catch { report = undefined; }
  const valid = closed(report, ["schema", "backend", "registered", "primed"]) && report.schema === reportSchema &&
    backends.has(report.backend) && typeof report.registered === "boolean" &&
    (report.backend !== "none" || report.registered === false) &&
    (report.registered ? typeof report.primed === "boolean" : report.primed === null);
  if (!valid) throw new Error(`malformed native video capability report: ${JSON.stringify(text)}`);
  return report;
}

// The one place the observed backend meets the host table. Both directions
// refuse: a host that declares none must not report a backend, and a host
// that declares one must report it registered and primed, so a Mac whose
// build lost VideoToolbox or a Linux build without libva refuses rather than
// quietly running `equipped`.
export function decideNativeVideo({ host, report, table }) {
  const hosts = verifyNativeVideoHosts(table);
  if (!Object.hasOwn(hosts, host)) throw new Error(`no native video declaration for host ${host}`);
  const expected = hosts[host];
  const { backend, registered, primed } = report;
  const observed = { host, expected, backend, registered, primed };
  if (expected === "none") {
    if (backend !== "none") {
      throw new Error(`host ${host} declares no native video backend, the viewer reports ${backend}`);
    }
    return { ...observed, state: "unavailable", reason: `no-backend-declared-for-${host}`, profile: "equipped" };
  }
  if (backend !== expected || !registered) {
    throw new Error(`host ${host} requires the ${expected} native video backend, ` +
      `the viewer reports ${registered ? backend : "none"}`);
  }
  if (primed !== true) throw new Error(`${backend} is compiled but did not decode the priming clip`);
  return { ...observed, state: "available", reason: null, profile: "equipped-native" };
}

const fileSha256 = path => createHash("sha256").update(readFileSync(path)).digest("hex");

// `host` is a parameter for the tests and probes, which must exercise the
// darwin and linux rows on any machine. The command line below offers no
// way to set it, so the gate always uses this process's own platform.
export function resolveNativeVideo(viewerPath, { host = process.platform } = {}) {
  const viewer = realpathSync(viewerPath);
  const binarySha256 = fileSha256(viewer);
  const stdout = execFileSync(viewer, ["--native-video-capability"],
    { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], timeout: 120_000 });
  assert.equal(fileSha256(viewer), binarySha256, "the viewer changed while reporting its native video capability");
  const report = parseNativeVideoReport(stdout);
  const table = JSON.parse(readFileSync(hostsTable, "utf8"));
  const decision = decideNativeVideo({ host, report, table });
  return { schema: nativeVideoRecordSchema, ...decision, binarySha256,
    invocations: [...nativeVideoInvocations], cases: [...nativeVideoCaseNames] };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [flag, viewer, ...extra] = process.argv.slice(2);
  if (flag !== "--viewer" || !viewer || extra.length) {
    process.stderr.write("usage: node native-video-capability.mjs --viewer PATH\n");
    process.exit(2);
  }
  try {
    process.stdout.write(JSON.stringify(resolveNativeVideo(viewer)) + "\n");
  } catch (error) {
    process.stderr.write(`native video capability: ${error.message}\n`);
    process.exit(1);
  }
}
