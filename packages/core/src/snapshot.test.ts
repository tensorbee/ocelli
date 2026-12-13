/**
 * The shell parser for the F-050 record.
 *
 * Magic, version and the error codes are the generated bindings. This file
 * does not restate a second table.
 */
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { SNAPSHOT_ERROR as GENERATED_ERROR } from "./generated.js";
import {
  SNAPSHOT_ERROR,
  SNAPSHOT_MAGIC,
  SNAPSHOT_VERSION,
  parseSnapshot,
} from "./index.js";

const RECORD = {
  magic: "OCS1",
  version: 1,
  viewportId: 1,
  displayArea: {
    cssWidth: 800,
    cssHeight: 600,
    columns: 512,
    rows: 512,
    columnMillimetres: 1,
    rowMillimetres: 1,
    shiftColumn: 0,
    shiftRow: 0,
    fitted: true,
    anchorX: 400,
    anchorY: 300,
    fitScale: 1,
  },
  camera: {
    panX: 12.5,
    panY: -4,
    zoom: 2,
    radians: 0,
    flipHorizontal: false,
    flipVertical: false,
  },
  presentation: {
    modality: { kind: "rescale", slope: 1, intercept: -1024 },
    voi: {
      kind: "window",
      center: 40,
      width: 400,
      function: "linear",
      ymin: 0,
      ymax: 255,
    },
    photometric: "monochrome2",
    evidence: { kind: "shape", shape: "inverse" },
    colormap: "grey",
  },
};

function bytesOf(value: unknown): Uint8Array {
  return new TextEncoder().encode(JSON.stringify(value));
}

describe("parseSnapshot", () => {
  it("reads the generated magic, version and error codes", () => {
    expect(SNAPSHOT_MAGIC).toBe("OCS1");
    expect(SNAPSHOT_VERSION).toBe(1);
    expect(SNAPSHOT_ERROR).toBe(GENERATED_ERROR);
    const codes = Object.values(SNAPSHOT_ERROR);
    expect(Math.min(...codes)).toBeGreaterThan(0);
    expect(new Set(codes).size).toBe(codes.length);
  });

  it("parses the documented record", () => {
    const parsed = parseSnapshot(bytesOf(RECORD));
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) {
      return;
    }
    expect(parsed.snapshot.magic).toBe(SNAPSHOT_MAGIC);
    expect(parsed.snapshot.version).toBe(SNAPSHOT_VERSION);
    expect(parsed.snapshot.camera.panX).toBe(12.5);
    expect(parsed.snapshot.camera.zoom).toBe(2);
    expect(parsed.snapshot.displayArea.anchorX).toBe(400);
    expect(parsed.snapshot.displayArea.fitScale).toBe(1);
    expect(parsed.snapshot.presentation.evidence).toEqual({
      kind: "shape",
      shape: "inverse",
    });
    expect(parsed.snapshot.presentation.modality).toEqual({
      kind: "rescale",
      slope: 1,
      intercept: -1024,
    });
    expect(JSON.stringify(parsed.snapshot)).not.toContain("matrix");
  });

  it("refuses an unknown version", () => {
    const parsed = parseSnapshot(bytesOf({ ...RECORD, version: 2 }));
    expect(parsed).toEqual({ ok: false, code: SNAPSHOT_ERROR.UnknownVersion });
  });

  it("refuses a bad magic", () => {
    const parsed = parseSnapshot(bytesOf({ ...RECORD, magic: "NOPE" }));
    expect(parsed).toEqual({ ok: false, code: SNAPSHOT_ERROR.BadMagic });
  });

  it("refuses malformed JSON", () => {
    const parsed = parseSnapshot(new TextEncoder().encode("{"));
    expect(parsed).toEqual({ ok: false, code: SNAPSHOT_ERROR.Json });
  });

  it("refuses an unknown field", () => {
    const parsed = parseSnapshot(bytesOf({ ...RECORD, matrix: [1] }));
    expect(parsed).toEqual({ ok: false, code: SNAPSHOT_ERROR.Json });
  });

  it("refuses an out-of-domain photometric name", () => {
    const parsed = parseSnapshot(
      bytesOf({
        ...RECORD,
        presentation: { ...RECORD.presentation, photometric: "cmyk" },
      }),
    );
    expect(parsed).toEqual({ ok: false, code: SNAPSHOT_ERROR.BadEnum });
  });
});

/**
 * F-300. The bytes the Rust session's `snapshot()` writes over an installed
 * VOI LUT item, checked in by the Rust test
 * `the_bound_snapshot_bytes_are_the_typescript_fixture`, which fails if they
 * drift. The binding's content, 0xF000_0000_0000_0001, is above 2^53, so it
 * travels as decimal digits and survives a parse and re-serialise exactly.
 */
describe("a snapshot taken over a VOI LUT item", () => {
  const fixture = new TextEncoder().encode(
    readFileSync(
      join(dirname(fileURLToPath(import.meta.url)), "snapshot-voi-binding.fixture.json"),
      "utf8",
    ),
  );

  it("parses the Rust writer's bytes with the binding named", () => {
    const parsed = parseSnapshot(fixture);
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) {
      return;
    }
    expect(parsed.snapshot.voiBinding).toEqual({
      index: 0,
      epoch: 1,
      content: "17293822569102704641",
      center: 40,
      width: 400,
      function: "linear",
    });
    expect(BigInt(parsed.snapshot.voiBinding?.content ?? "0")).toBe(0xf000_0000_0000_0001n);
  });

  it("round-trips the content above 2^53 exactly", () => {
    const parsed = parseSnapshot(fixture);
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) {
      return;
    }
    const again = parseSnapshot(bytesOf(parsed.snapshot));
    expect(again).toEqual(parsed);
    expect(new TextDecoder().decode(bytesOf(parsed.snapshot))).toContain(
      '"content":"17293822569102704641"',
    );
  });

  it("refuses a content that is not canonical u64 decimal digits", () => {
    const record = JSON.parse(new TextDecoder().decode(fixture)) as {
      voiBinding: Record<string, unknown>;
    };
    for (const content of [
      Number("17293822569102704641"),
      "18446744073709551616",
      "01",
      "-1",
      "1e3",
      "",
    ]) {
      const bad = { ...record, voiBinding: { ...record.voiBinding, content } };
      expect(parseSnapshot(bytesOf(bad))).toEqual({ ok: false, code: SNAPSHOT_ERROR.Json });
    }
    expect(
      parseSnapshot(bytesOf({ ...record, voiBinding: { ...record.voiBinding, extra: 1 } })),
    ).toEqual({ ok: false, code: SNAPSHOT_ERROR.Json });
    expect(
      parseSnapshot(
        bytesOf({ ...record, voiBinding: { ...record.voiBinding, content: "18446744073709551615" } }),
      ).ok,
    ).toBe(true);
  });
});
