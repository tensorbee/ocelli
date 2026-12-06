import {
  MAX_CAPTURE_PIXELS,
  writeRenderedSecondaryCapture,
  type RenderedSecondaryCapture,
} from "../../../packages/core/src/secondary-capture.js";
import { newUid } from "../../../packages/core/src/tid1500.js";

type CaptureProvenance = Pick<RenderedSecondaryCapture, "sourceStudy" | "sources" | "identity" | "pixelAspectRatio">;

export type CaptureResult =
  | { ok: true; blob: Blob; name: string }
  | { ok: false; name: "capture-extent" | "capture-raster" | "capture-source" };

/** Encode where the settled canvas is owned. Only the completed document leaves its owner. */
export function encodeRenderedCanvas(
  canvas: HTMLCanvasElement | OffscreenCanvas,
  provenance: CaptureProvenance,
): CaptureResult {
  const { width, height } = canvas;
  const count = width * height;
  if (width <= 0 || height <= 0 || width > 65535 || height > 65535 || count > MAX_CAPTURE_PIXELS) {
    return { ok: false, name: "capture-extent" };
  }

  let rgba: Uint8ClampedArray;
  try {
    const scratch = new OffscreenCanvas(width, height);
    try {
      // All image surfaces show transparent pixels on black.
      const context = scratch.getContext("2d", { alpha: false, willReadFrequently: true });
      if (!context) return { ok: false, name: "capture-raster" };
      context.fillStyle = "#000";
      context.fillRect(0, 0, width, height);
      context.drawImage(canvas, 0, 0);
      rgba = context.getImageData(0, 0, width, height).data;
    } finally {
      scratch.width = 0;
      scratch.height = 0;
    }
  } catch {
    return { ok: false, name: "capture-raster" };
  }

  let samples = 1;
  for (let offset = 0; offset < rgba.length; offset += 4) {
    if (rgba[offset] !== rgba[offset + 1] || rgba[offset] !== rgba[offset + 2]) {
      samples = 3;
      break;
    }
  }
  try {
    const pixels = new Uint8Array(count * samples);
    for (let source = 0, target = 0; source < rgba.length; source += 4) {
      pixels[target++] = rgba[source]!;
      if (samples === 3) {
        pixels[target++] = rgba[source + 1]!;
        pixels[target++] = rgba[source + 2]!;
      }
    }
    const series = newUid();
    const instance = newUid();
    const bytes = writeRenderedSecondaryCapture({
      ...provenance,
      series,
      instance,
      columns: width,
      rows: height,
      format: samples === 1 ? "MONOCHROME2" : "RGB",
      pixels,
    });
    if (bytes === null) return { ok: false, name: "capture-source" };
    // The builders return owned ArrayBuffers. Slice the view if that changes.
    const buffer = bytes.buffer instanceof ArrayBuffer && bytes.byteOffset === 0 &&
      bytes.byteLength === bytes.buffer.byteLength ? bytes.buffer : new Uint8Array(bytes).buffer;
    return {
      ok: true,
      blob: new Blob([buffer], { type: "application/dicom" }),
      name: "capture-" + instance + ".dcm",
    };
  } catch {
    return { ok: false, name: "capture-source" };
  }
}
