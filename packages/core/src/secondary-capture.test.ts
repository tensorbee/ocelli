import { runInNewContext } from "node:vm";
import { describe, expect, it } from "vitest";

import dcmjs from "dcmjs";

import {
  readSecondaryCapture,
  writeRenderedSecondaryCapture,
  writeSecondaryCapture,
  type RenderedSecondaryCapture,
  type SecondaryCaptureRequest,
} from "./secondary-capture.js";

const request: SecondaryCaptureRequest = {
  study: "2.25.21",
  series: "2.25.22",
  instance: "2.25.20",
  columns: 2,
  rows: 2,
  pixels: new Uint8Array([0, 1, 2, 3]),
};

function natural(bytes: Uint8Array): Record<string, unknown> {
  const copy = new ArrayBuffer(bytes.byteLength);
  new Uint8Array(copy).set(bytes);
  const dict = dcmjs.data.DicomMessage.readFile(copy);
  return dcmjs.data.DicomMetaDictionary.naturalizeDataset(dict.dict);
}

describe("Secondary Capture", () => {
  it("reads bytes 0, 1, 2 and 3 back", () => {
    const bytes = writeSecondaryCapture(request);
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const loaded = readSecondaryCapture(bytes);
    expect(loaded).not.toBeNull();
    if (loaded === null) {
      throw new Error("expected pixels");
    }
    expect(loaded.columns).toBe(2);
    expect(loaded.rows).toBe(2);
    expect(Array.from(loaded.pixels)).toEqual([0, 1, 2, 3]);
    const dataset = natural(bytes);
    expect(dataset.SOPClassUID).toBe("1.2.840.10008.5.1.4.1.1.7");
    expect(dataset.PhotometricInterpretation).toBe("MONOCHROME2");
    expect(dataset.BitsAllocated).toBe(8);
    expect(dataset.ConversionType).toBe("WSD");
    expect(dataset.WindowCenter).toBeUndefined();
    expect(dataset.WindowWidth).toBeUndefined();
    expect(dataset.PatientName).toBeUndefined();
    expect(dataset.PatientID).toBeUndefined();
  });

  it("returns nothing for a short pixel buffer", () => {
    expect(
      writeSecondaryCapture({
        ...request,
        pixels: new Uint8Array([0, 1, 2]),
      }),
    ).toBeNull();
    expect(writeSecondaryCapture({ ...request, columns: 0 })).toBeNull();
    expect(writeSecondaryCapture({ ...request, study: "1.2.3" })).toBeNull();
    expect(
      writeSecondaryCapture({
        ...request,
        columns: 65536,
        rows: 1,
        pixels: new Uint8Array(65536),
      }),
    ).toBeNull();
  });

  it("refuses a raster above the pixel bound before it crosses to Wasm", () => {
    // 4096 x 2048 = 8,388,608, exactly MAX_CAPTURE_PIXELS; one more row is
    // over the bound. The pixel view stays one byte, so the test proves the
    // shape is refused before any large copy.
    expect(
      writeSecondaryCapture({ ...request, columns: 4096, rows: 2048, pixels: new Uint8Array(1) }),
    ).toBeNull();
    expect(
      writeRenderedSecondaryCapture({
        ...rendered,
        columns: 4096,
        rows: 2049,
        pixels: new Uint8Array(1),
      }),
    ).toBeNull();
  });

  it("writes and reads a 4096 by 2049 basic capture", () => {
    // The basic capture has no MAX_CAPTURE_PIXELS; the legacy writer accepted
    // this raster, which is 4096 bytes over the rendered bound.
    const pixels = new Uint8Array(4096 * 2049);
    pixels[0] = 1;
    pixels[pixels.length - 1] = 2;
    const bytes = writeSecondaryCapture({
      ...request,
      columns: 4096,
      rows: 2049,
      pixels,
    });
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const loaded = readSecondaryCapture(bytes);
    expect(loaded).not.toBeNull();
    if (loaded === null) {
      throw new Error("expected pixels");
    }
    expect(loaded.columns).toBe(4096);
    expect(loaded.rows).toBe(2049);
    expect(loaded.pixels.length).toBe(pixels.length);
    expect(loaded.pixels[0]).toBe(1);
    expect(loaded.pixels[pixels.length - 1]).toBe(2);
  });

  it("writes and reads the 64 MiB basic raster boundary", () => {
    // 8192 x 8192 is exactly DOCUMENT_BASIC_PIXELS_MAX. The data set adds a
    // few hundred image-module bytes, so the reader's bound has to carry
    // that headroom. Before F-330's boundary fix the writer returned bytes
    // its own reader refused.
    const pixels = new Uint8Array(8192 * 8192);
    pixels[0] = 1;
    pixels[pixels.length - 1] = 2;
    const bytes = writeSecondaryCapture({
      ...request,
      columns: 8192,
      rows: 8192,
      pixels,
    });
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const loaded = readSecondaryCapture(bytes);
    expect(loaded).not.toBeNull();
    if (loaded === null) {
      throw new Error("expected pixels");
    }
    expect(loaded.columns).toBe(8192);
    expect(loaded.rows).toBe(8192);
    expect(loaded.pixels.length).toBe(pixels.length);
    expect(loaded.pixels[0]).toBe(1);
    expect(loaded.pixels[loaded.pixels.length - 1]).toBe(2);
  });

  it("refuses a raster one row over the ceiling and accepts a valid retry", () => {
    // 8193 x 8192 = 64 MiB + 8,192 bytes. The shape is valid and the buffer
    // matches it, so only the raster ceiling can refuse it. The retry proves
    // the refusal left no state behind.
    const oversized = new Uint8Array(8193 * 8192);
    expect(
      writeSecondaryCapture({
        ...request,
        columns: 8193,
        rows: 8192,
        pixels: oversized,
      }),
    ).toBeNull();
    const bytes = writeSecondaryCapture(request);
    expect(bytes).not.toBeNull();
    const loaded = bytes === null ? null : readSecondaryCapture(bytes);
    expect(loaded?.pixels).toEqual(request.pixels);
  });

  it("returns nothing for a detached buffer or view", () => {
    const buffer = new ArrayBuffer(8);
    structuredClone(buffer, { transfer: [buffer] });
    expect(readSecondaryCapture(buffer)).toBeNull();
    const view = new Uint8Array(new ArrayBuffer(8));
    structuredClone(view.buffer, { transfer: [view.buffer] });
    expect(readSecondaryCapture(view)).toBeNull();
    expect(readSecondaryCapture(-1 as unknown as ArrayBuffer)).toBeNull();
  });

  it("reads exact Part 10 bytes from a buffer or offset view in another realm", () => {
    const bytes = writeSecondaryCapture(request);
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const foreign = runInNewContext(
      `const padded = new Uint8Array(bytes.length + 4);
       padded.fill(255);
       padded.set(bytes, 2);
       ({ buffer: Uint8Array.from(bytes).buffer, view: padded.subarray(2, -2) });`,
      { bytes },
    ) as { buffer: ArrayBuffer; view: Uint8Array };
    expect(foreign.buffer).not.toBeInstanceOf(ArrayBuffer);
    expect(foreign.view).not.toBeInstanceOf(Uint8Array);
    for (const input of [foreign.buffer, foreign.view]) {
      expect(readSecondaryCapture(input)).toEqual({
        columns: request.columns,
        rows: request.rows,
        pixels: request.pixels,
      });
    }
  });

  it("reads the intrinsic byte interval of a decorated Uint8Array", () => {
    const bytes = writeSecondaryCapture(request);
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const padded = new Uint8Array(bytes.length + 4).fill(255);
    padded.set(bytes, 2);
    const view = padded.subarray(2, -2);
    Object.defineProperties(view, {
      buffer: { value: new ArrayBuffer(0) },
      byteOffset: { value: 0 },
      byteLength: { value: 0 },
      length: { value: 0 },
    });
    expect(readSecondaryCapture(view)).toEqual({
      columns: request.columns,
      rows: request.rows,
      pixels: request.pixels,
    });
  });

  it("returns nothing for missing or non-Uint8 pixels instead of throwing", () => {
    const missing = { ...request } as Record<string, unknown>;
    delete missing.pixels;
    expect(writeSecondaryCapture(missing as unknown as SecondaryCaptureRequest)).toBeNull();
    expect(
      writeSecondaryCapture({
        ...request,
        pixels: new Uint16Array(2) as unknown as Uint8Array,
      }),
    ).toBeNull();

    const renderedMissing = { ...rendered, format: "RGB" } as Record<string, unknown>;
    delete renderedMissing.pixels;
    expect(
      writeRenderedSecondaryCapture(renderedMissing as unknown as RenderedSecondaryCapture),
    ).toBeNull();
    expect(
      writeRenderedSecondaryCapture({
        ...rendered,
        pixels: new Uint16Array(3) as unknown as Uint8Array,
      }),
    ).toBeNull();
  });

  it("reads an odd 3 by 3 ramp back without the even-length pad", () => {
    const ramp = new Uint8Array([0, 1, 2, 3, 4, 5, 6, 7, 8]);
    const bytes = writeSecondaryCapture({
      ...request,
      columns: 3,
      rows: 3,
      pixels: ramp,
    });
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const loaded = readSecondaryCapture(bytes);
    expect(loaded).not.toBeNull();
    if (loaded === null) {
      throw new Error("expected pixels");
    }
    expect(loaded.columns).toBe(3);
    expect(loaded.rows).toBe(3);
    expect(Array.from(loaded.pixels)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8]);
  });

  it("returns nothing when the even-length pad is not zero", () => {
    const ramp = new Uint8Array([0, 1, 2, 3, 4, 5, 6, 7, 8]);
    const bytes = writeSecondaryCapture({
      ...request,
      columns: 3,
      rows: 3,
      pixels: ramp,
    });
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const copy = new ArrayBuffer(bytes.byteLength);
    new Uint8Array(copy).set(bytes);
    const dict = dcmjs.data.DicomMessage.readFile(copy);
    const dataset = dcmjs.data.DicomMetaDictionary.naturalizeDataset(dict.dict);
    const stored = dataset.PixelData;
    const buffer = Array.isArray(stored) ? stored[0] : stored;
    if (!(buffer instanceof ArrayBuffer)) {
      throw new Error("expected pixel bytes");
    }
    const pixels = new Uint8Array(buffer);
    const last = pixels.length - 1;
    const pad = pixels[last];
    if (pad === undefined || pad !== 0) {
      throw new Error("expected a zero pad");
    }
    pixels[last] = 1;
    dataset.PixelData = pixels;
    dataset._vrMap = { PixelData: "OB" };
    const rewritten = new dcmjs.data.DicomDict(dict.meta);
    rewritten.dict = dcmjs.data.DicomMetaDictionary.denaturalizeDataset(dataset);
    const view = rewritten.write();
    const next = view instanceof Uint8Array ? view : new Uint8Array(view);
    expect(readSecondaryCapture(next)).toBeNull();
  });

  it("writes the same bytes for the same request", () => {
    const first = writeSecondaryCapture(request);
    const second = writeSecondaryCapture(request);
    expect(first).not.toBeNull();
    expect(Array.from(first ?? [])).toEqual(Array.from(second ?? []));
  });

  it("writes the Type 1 file meta of PS3.10 Table 7.1-1", () => {
    // F-215 review pass 2. File Meta Information Version (0002,0001), OB
    // 00H 01H, and Implementation Class UID (0002,0012).
    const bytes = writeSecondaryCapture(request);
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const copy = new ArrayBuffer(bytes.byteLength);
    new Uint8Array(copy).set(bytes);
    const meta = dcmjs.data.DicomMessage.readFile(copy).meta as Record<string, { Value: unknown[] } | undefined>;
    const version = meta["00020001"]?.Value[0];
    expect(Array.from(new Uint8Array(version instanceof ArrayBuffer ? version : new ArrayBuffer(0)))).toEqual([0, 1]);
    expect(typeof meta["00020012"]?.Value[0]).toBe("string");
  });
});

const rendered: RenderedSecondaryCapture = {
  sourceStudy: "1.2.826.0.1.3680043.10.9000.1",
  sources: [{
    series: "1.2.826.0.1.3680043.10.9000.2",
    sopClass: "1.2.840.10008.5.1.4.1.1.2.1",
    instance: "1.2.826.0.1.3680043.10.9000.3",
    referencedFrame: 3,
  }],
  series: "2.25.8901",
  instance: "2.25.8902",
  columns: 3,
  rows: 1,
  format: "RGB",
  pixels: new Uint8Array([99, 7, 21, 51, 5, 17, 42, 250, 30, 2, 99]).subarray(1, -1),
  identity: { patientName: "Synthétique^Fantôme", studyDate: "20240229", studyTime: "071423.51" },
};

describe("rendered Secondary Capture", () => {
  it("writes vertical:horizontal aspect without calibration or a raster change", () => {
    const plain = writeRenderedSecondaryCapture(rendered);
    const square = writeRenderedSecondaryCapture({ ...rendered, pixelAspectRatio: [2, 2] });
    expect(plain).not.toBeNull();
    expect(square).toEqual(plain);

    for (const pair of [[2, 1], [1, 2]] as const) {
      const bytes = writeRenderedSecondaryCapture({ ...rendered, pixelAspectRatio: pair });
      if (bytes === null || plain === null) throw new Error("expected capture");
      const dataset = natural(bytes);
      expect((dataset.PixelAspectRatio as number[]).map(Number)).toEqual(pair);
      expect(dataset.PixelSpacing).toBeUndefined();
      expect(dataset.ImagerPixelSpacing).toBeUndefined();
      expect(dataset.ImageOrientationPatient).toBeUndefined();
      expect(dataset.PixelData).toEqual(natural(plain).PixelData);
    }
    expect(writeRenderedSecondaryCapture({ ...rendered, pixelAspectRatio: [0, 1] })).toBeNull();
    expect(writeRenderedSecondaryCapture({ ...rendered, pixelAspectRatio: [1, 1.5] })).toBeNull();
    expect(writeRenderedSecondaryCapture({ ...rendered, pixelAspectRatio: [2147483648, 1] })).toBeNull();
  });

  it("writes the interleaved rendered raster and its frame reference", () => {
    const bytes = writeRenderedSecondaryCapture(rendered);
    if (bytes === null) throw new Error("expected bytes");
    const dataset = natural(bytes);
    expect(dataset).toMatchObject({
      SOPClassUID: "1.2.840.10008.5.1.4.1.1.7",
      SOPInstanceUID: rendered.instance,
      StudyInstanceUID: rendered.sourceStudy,
      SeriesInstanceUID: rendered.series,
      ConversionType: "WSD",
      ImageType: ["DERIVED", "SECONDARY"],
      SamplesPerPixel: 3,
      PhotometricInterpretation: "RGB",
      PlanarConfiguration: 0,
      Rows: 1,
      Columns: 3,
      StudyDate: "20240229",
      StudyTime: "071423.51",
      SourceImageSequence: {
        ReferencedSOPClassUID: rendered.sources[0]?.sopClass,
        ReferencedSOPInstanceUID: rendered.sources[0]?.instance,
        ReferencedFrameNumber: [3],
      },
    });
    expect(dataset.ImageOrientationPatient).toBeUndefined();
    expect(dataset.WindowCenter).toBeUndefined();
    const stored = dataset.PixelData;
    const buffer = Array.isArray(stored) ? stored[0] : stored;
    if (!(buffer instanceof ArrayBuffer)) throw new Error("expected bytes");
    expect(Array.from(new Uint8Array(buffer))).toEqual([7, 21, 51, 5, 17, 42, 250, 30, 2, 0]);
  });

  it("groups two frames from the same instance and admits another image", () => {
    const source = rendered.sources[0]!;
    const bytes = writeRenderedSecondaryCapture({
      ...rendered,
      format: "MONOCHROME2",
      pixels: new Uint8Array([201, 16, 93]),
      sources: [
        source,
        { ...source, referencedFrame: 5 },
        { series: source.series, sopClass: source.sopClass, instance: "2.25.8903" },
      ],
      identity: {},
    });
    if (bytes === null) throw new Error("expected bytes");
    const dataset = natural(bytes);
    expect(dataset.SamplesPerPixel).toBe(1);
    expect(dataset.PlanarConfiguration).toBeUndefined();
    expect(dataset.SourceImageSequence).toMatchObject([
      { ReferencedSOPInstanceUID: source.instance, ReferencedFrameNumber: [3, 5] },
      { ReferencedSOPInstanceUID: "2.25.8903" },
    ]);
    expect(dataset.PatientID).toBeNull();
    expect(dataset.PatientOrientation).toEqual([]);
  });

  it("refuses invalid provenance, identity or raster before encoding", () => {
    const source = rendered.sources[0]!;
    const invalid: Partial<RenderedSecondaryCapture>[] = [
      { sourceStudy: "2.25.01" },
      { sources: [] },
      { sources: [{ ...source, referencedFrame: 0 }] },
      { sources: [{ ...source, referencedFrame: 2_147_483_648 }] },
      { sources: [source, source] },
      { sources: [source, { ...source, referencedFrame: 5, series: "2.25.79" }] },
      { instance: rendered.series },
      { instance: source.instance },
      { series: source.series },
      { series: "2.25.340282366920938463463374607431768211456" },
      { columns: 4096, rows: 2049, pixels: new Uint8Array() },
      { pixels: new Uint8Array(8) },
      { identity: { patientBirthDate: "20230229" } },
      { identity: { studyTime: "246012" } },
      { identity: { accession: "12345678901234567" } },
      { identity: { patientName: "Synthetic\\Second" } },
    ];
    for (const change of invalid) {
      expect(writeRenderedSecondaryCapture({ ...rendered, ...change })).toBeNull();
    }
    expect(() => writeRenderedSecondaryCapture({ ...rendered, unknown: 1 } as RenderedSecondaryCapture))
      .toThrow("has no option");
  });

  it("refuses an unexpected identity key or source key, and still writes ordinary input", () => {
    // F-330 restores the legacy nested refusals exactly. The legacy writer
    // called refuseUnknownOptions on the identity and on every source inside
    // its catch, so an unexpected key returned null rather than writing a
    // document that silently dropped it.
    const identity = {
      ...rendered.identity,
      unexpected: "x",
    } as unknown as RenderedSecondaryCapture["identity"];
    expect(writeRenderedSecondaryCapture({ ...rendered, identity })).toBeNull();

    const source = {
      ...rendered.sources[0],
      unexpected: "x",
    } as unknown as RenderedSecondaryCapture["sources"][number];
    expect(writeRenderedSecondaryCapture({ ...rendered, sources: [source] })).toBeNull();

    expect(writeRenderedSecondaryCapture(rendered)).not.toBeNull();
    expect(writeRenderedSecondaryCapture({ ...rendered, identity: {} })).not.toBeNull();
  });
});
