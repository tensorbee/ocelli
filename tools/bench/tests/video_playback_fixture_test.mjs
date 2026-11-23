import { test } from "node:test";
import assert from "node:assert/strict";

import {
  ensureVideoFixture,
  readVideoFixtureGold,
  validateVideoFixture,
  videoFixtureCommand,
  videoFixtureLayout,
  VIDEO_WORKLOAD_IDS,
  VIDEO_WORKLOADS,
} from "../src/video_playback_fixture.mjs";

const goldFor = (workload) => {
  const definition = VIDEO_WORKLOADS[workload];
  const decoded = Array.from({ length: definition.frames }, (_, n) => ({
    n, identity: n,
    y: "a".repeat(64), cb: "b".repeat(64), cr: "c".repeat(64),
  }));
  return {
    workload,
    ...definition,
    codec: "h264", profile: "High", level: "4.1", container: "mp4",
    ffmpeg: "ffmpeg version 9 synthetic",
    clip_sha256: "d".repeat(64),
    generator_sha256: "e".repeat(64),
    dicom_sha256: "d".repeat(64),
    observed: {
      frames: definition.frames,
      random_access: Array.from({ length: definition.frames / definition.gop }, (_, n) => n * definition.gop),
    },
    decoded_frames: decoded,
  };
};

const ioFor = (files) => ({
  stat: async (path) => {
    if (!(path in files)) throw new Error(`absent ${path}`);
    return { size: files[path].length };
  },
  read: async (path) => {
    if (!(path in files)) throw new Error(`absent ${path}`);
    return files[path];
  },
  digest: async (path) => files[`${path}#digest`] ?? "d".repeat(64),
});

test("the fixture command and layout are the corpus producer's contract", () => {
  assert.deepEqual(videoFixtureCommand("hd", "/out"), {
    command: "uv",
    args: ["run", "scripts/corpus_synth.py", "--benchmark-video", "hd", "--out", "/out"],
  });
  assert.deepEqual(videoFixtureLayout("hd"), {
    dicom: "dicom/video_hd.dcm", stream: "stream/video_hd.mp4", gold: "stream/video_hd_gold.json",
  });
  assert.throws(() => videoFixtureCommand("uhd", "/out"), /unknown video workload/);
  assert.deepEqual(VIDEO_WORKLOAD_IDS, ["hd", "sd"]);
});

test("a gold record asserting every identity 0 to 299 validates, past 256 included", () => {
  const gold = readVideoFixtureGold(JSON.stringify(goldFor("hd")), "hd");
  assert.equal(gold.frames, 300);
  assert.equal(gold.decoded_frames[299].identity, 299);
});

test("a generator or reader truncated at one byte is refused, never accepted", () => {
  const truncated = goldFor("hd");
  truncated.decoded_frames = truncated.decoded_frames.slice(0, 256);
  assert.throws(() => readVideoFixtureGold(JSON.stringify(truncated), "hd"), /every decoded frame/);
  const wrongIdentity = goldFor("hd");
  wrongIdentity.decoded_frames[260].identity = 0;
  assert.throws(() => readVideoFixtureGold(JSON.stringify(wrongIdentity), "hd"), /identity/);
});

test("probe facts, digests and declarations are each held against the workload", () => {
  const cases = [
    ["codec", "mjpeg", /codec, profile or container/],
    ["level", "5.1", /level/],
  ];
  for (const [field, value, expectation] of cases) {
    const gold = goldFor("sd");
    gold[field] = value;
    assert.throws(() => readVideoFixtureGold(JSON.stringify(gold), "sd"), expectation);
  }
  const rate = goldFor("sd");
  rate.rate = 30;
  assert.throws(() => readVideoFixtureGold(JSON.stringify(rate), "sd"), /rate differs/);
  const access = goldFor("hd");
  access.observed.random_access = [0, 15];
  assert.throws(() => readVideoFixtureGold(JSON.stringify(access), "hd"), /random access/);
  const digest = goldFor("hd");
  digest.clip_sha256 = "xyz";
  assert.throws(() => readVideoFixtureGold(JSON.stringify(digest), "hd"), /clip digest/);
  const noPart10 = goldFor("hd");
  delete noPart10.dicom_sha256;
  assert.throws(() => readVideoFixtureGold(JSON.stringify(noPart10), "hd"), /no Part 10 digest/);
  const badGenerator = goldFor("hd");
  badGenerator.generator_sha256 = "not-a-digest";
  assert.throws(() => readVideoFixtureGold(JSON.stringify(badGenerator), "hd"), /generator source digest/);
});

test("validate refuses an absent file, a stream that betrays its digest, or a missing Part 10 file", async () => {
  const gold = JSON.stringify(goldFor("hd"));
  const present = {
    "root/stream/video_hd_gold.json": gold,
    "root/stream/video_hd.mp4": "mp4",
    "root/dicom/video_hd.dcm": "dicom",
  };
  const validated = await validateVideoFixture("root", "hd", ioFor(present));
  assert.equal(validated.workload, "hd");
  assert.equal(validated.identity.clip_sha256, "d".repeat(64));
  assert.equal(validated.identity.dicom_bytes, 5);
  assert.equal(validated.identity.dicom_sha256, "d".repeat(64), "the actual Part 10 digest is recorded");
  assert.equal(validated.identity.generator_sha256, "e".repeat(64), "the generator's own source digest is recorded");

  await assert.rejects(
    validateVideoFixture("root", "hd", ioFor({ "root/stream/video_hd.mp4": "mp4", "root/dicom/video_hd.dcm": "dicom" })),
    /no gold record/,
  );
  const wrongStream = { ...present, "root/stream/video_hd.mp4#digest": "e".repeat(64) };
  await assert.rejects(validateVideoFixture("root", "hd", ioFor(wrongStream)), /does not match its gold/);
  const noDicom = { "root/stream/video_hd_gold.json": gold, "root/stream/video_hd.mp4": "mp4" };
  await assert.rejects(validateVideoFixture("root", "hd", ioFor(noDicom)), /no Part 10 file/);
});

test("a Part 10 file that merely exists is refused when its bytes are not the audited wrap", async () => {
  const gold = JSON.stringify(goldFor("hd"));
  const unrelated = {
    "root/stream/video_hd_gold.json": gold,
    "root/stream/video_hd.mp4": "mp4",
    "root/dicom/video_hd.dcm": "unrelated bytes",
    "root/dicom/video_hd.dcm#digest": "0".repeat(64),
  };
  await assert.rejects(
    validateVideoFixture("root", "hd", ioFor(unrelated)),
    /Part 10 file does not match its gold record's Part 10 digest/,
  );
});

test("ensure validates first, generates only when refused, and refuses a generator that lies", async () => {
  const gold = JSON.stringify(goldFor("hd"));
  let generated = 0;
  const empty = {};
  const fixture = await ensureVideoFixture("root", "hd", {
    io: ioFor(empty),
    generate: async (root, workload) => {
      generated += 1;
      assert.equal(workload, "hd");
      empty["root/stream/video_hd_gold.json"] = gold;
      empty["root/stream/video_hd.mp4"] = "mp4";
      empty["root/dicom/video_hd.dcm"] = "dicom";
    },
  });
  assert.equal(generated, 1);
  assert.equal(fixture.identity.dicom_bytes, 5);

  await assert.rejects(ensureVideoFixture("root", "hd", {
    io: ioFor({}),
    generate: async () => {},
  }), /did not become valid after generation/);

  const already = await ensureVideoFixture("root", "hd", { io: ioFor({ ...empty }) });
  assert.equal(generated, 1, "a valid fixture is never generated again");
  assert.equal(already.identity.clip_sha256, fixture.identity.clip_sha256);

  await assert.rejects(ensureVideoFixture("root", "hd", { io: ioFor({}) }), /no gold record/);
});
