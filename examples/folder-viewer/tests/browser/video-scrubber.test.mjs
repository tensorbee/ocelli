import assert from "node:assert/strict";
import { test } from "node:test";
import { verifyNativeVideoScrubber, verifyVideoScrubber } from "./video.mjs";

const copy = value => JSON.parse(JSON.stringify(value));
function physical(frame) {
  return { frame, wanted: frame, file: "video_h264_mp4.dcm", visible: true, width: 64, height: 64,
    counter: `${frame + 1} / 60`, rgbSha256: "a".repeat(64),
    blocks: Array.from({ length: 8 }, (_, index) => ((frame >> (2 * (7 - index))) & 3) * 85), neutral: 128, opaque: true };
}
const want = { file: "native-source", page: "native-page", slot: 0, sample: 59, issue: 9, epoch: 1 };
const row = {
  route: "native-platform", name: "video_h264_mp4", sha256: "1".repeat(64), transferSyntax: "1.2.840.10008.1.2.4.102",
  source: { file: want.file, page: want.page, container: "Mp4", producer: "native", bitsStored: 8, samples: 60,
    visibleSize: { width: 64, height: 64 }, codec: "avc1.64000a" },
  control: { selector: "#scrub", visible: true, enabled: true }, min: "0", max: "59", previousValue: "0", value: "59",
  key: "End", focused: true, seed: physical(0), selected: physical(59),
  transport: { http: { method: "POST", path: "/video-want", status: 200, file: want.file, page: want.page,
    sample: "59", slot: "0", issue: "9", epoch: "1", acknowledgement: { ...want, hit: true } },
  raster: { method: "POST", path: "/preview", status: 200, file: want.file, sample: "59",
    preview: { frame: "59", shape: [64, 64, 3], length: 12288, sha256: "a".repeat(64) } },
  worker: { retargets: [], shows: [], uploads: [] } },
};

function workerPath(hit) {
  const evidence = copy(row);
  evidence.source.producer = "webcodecs";
  evidence.route = hit ? "webcodecs-resident" : "webcodecs-worker-upload";
  evidence.transport.http.acknowledgement.hit = hit;
  evidence.transport.worker.retargets = [{ command: { type: "folderRetarget", id: 5, want },
    replies: [{ type: "folderRetargeted", id: 5, want, ok: true, code: 0 }] }];
  if (!hit) {
    evidence.transport.worker.shows = [{ command: { type: "folderShow", id: 6, want },
      replies: [{ type: "folderShown", id: 6, want, ok: true, code: 0 }] }];
    evidence.transport.worker.uploads = [{ kind: "http", path: "/video-frame", file: want.file, slot: "0",
      issue: "9", sample: "59", epoch: "1" }];
  }
  return evidence;
}

test("the real Scrubber acceptance model supports native, WebCodecs upload and WebCodecs resident evidence independently", () => {
  verifyVideoScrubber(row);
  verifyVideoScrubber(workerPath(false));
  verifyVideoScrubber(workerPath(true));
  const tsHevc = { ...row, name: "video_hevc_main_ts", transferSyntax: "1.2.840.10008.1.2.4.107",
    source: { ...row.source, container: "MpegTs", codec: "hvc1.1.6.L30.B0" },
    seed: { ...row.seed, file: "video_hevc_main_ts.dcm" }, selected: { ...row.selected, file: "video_hevc_main_ts.dcm" } };
  verifyVideoScrubber(tsHevc);
});

test("the Scrubber requires an addressed native acknowledgement and exact rendered bytes on the actual producer", () => {
  for (const edit of [
    value => { value.name = "video_hevc_main10_mp4"; },
    value => { value.name = "video_mpeg2_es"; },
    value => { value.focused = false; },
    value => { value.control.visible = false; },
    value => { value.selected.blocks = physical(0).blocks; },
    value => { value.source.bitsStored = 10; },
    value => { value.transport.http.acknowledgement.hit = false; },
    value => { value.transport.http.acknowledgement.issue += 1; },
    value => { value.transport.raster.preview.sha256 = "b".repeat(64); },
    value => { value.transport.raster.preview.frame = "0"; },
    value => { value.transport.worker.shows = workerPath(false).transport.worker.shows; },
  ]) {
    const invalid = copy(row);
    edit(invalid);
    assert.throws(() => verifyVideoScrubber(invalid));
  }
  for (const edit of [
    value => { value.transport.worker.retargets = []; },
    value => { value.transport.worker.shows[0].replies[0].id += 1; },
    value => { value.transport.worker.uploads = []; },
    value => { value.transport.worker.uploads[0].issue = "8"; },
  ]) {
    const invalid = workerPath(false);
    edit(invalid);
    assert.throws(() => verifyVideoScrubber(invalid));
  }
});

test("equipped native scrubber refuses host refusal and a valid WebCodecs fallback", () => {
  assert.throws(() => verifyNativeVideoScrubber({ disposition: "named-host-refusal" }), /paint the expected/u);
  for (const cached of [false, true]) {
    const row = { ...workerPath(cached), disposition: "scrubber-painted" };
    verifyVideoScrubber(row);
    assert.throws(() => verifyNativeVideoScrubber(row), /native publication/u);
  }
});

test("equipped native Scrubber accepts only its exact approved bytes", () => {
  const approved = "1175dac2b126b5baab02121eaa3ff67827e76dea5c007b3e1ac045c8272d1887";
  const physicalNative = { ...row, disposition: "scrubber-painted", sha256: approved };
  verifyNativeVideoScrubber(physicalNative);
  assert.throws(() => verifyNativeVideoScrubber({ ...physicalNative, sha256: "1".repeat(64) }), /wrong approved native fixture digest/u);
});
