// The oracle ECG comparison page (F-288). Runs inside headless Chromium,
// driven by src/ecg.mjs. It exposes one object, `window.__oracleEcg`, with
// `ready()` once and `render()` per record, the same shape app.mjs uses for
// `window.__oracle`.
//
// The page measures the pinned 5.8.2 ECG viewports, never the showcase. Per
// record it naturalises the Part 10 bytes under a distinct image id through
// the NATURALIZED add path, records the ECG and CALIBRATION metadata modules
// the viewports then resolve, drives the legacy ECG viewport through
// `setEcg(imageId)` and, on the one requested record, the generic ECG_NEXT
// viewport through `setDisplaySets`, and reads the drawn canvas back as row
// summaries. No pixel leaves the page: the readback is classified into per
// row counts of trace white, baseline brown and label yellow plus each row's
// first and last white column, and only those numbers cross back to the
// driver.
//
// The load path reaches `@cornerstonejs/metadata`'s `ecgFromInstanceProvider`
// at priority 4000 (ecgFromInstance.js lines 181 to 189), registered by
// `dicomImageLoader.init` through `registerLoaders` and so
// `registerDefaultProviders` (wadouri/register.js line 17). The plan's open
// question 3 named this wiring as unexecuted at design time, with AC1 as the
// positive control that gates every other row.

import {
  Enums,
  RenderingEngine,
  init as coreInit,
  version as coreVersion,
} from "@cornerstonejs/core";
import dicomImageLoader from "@cornerstonejs/dicom-image-loader";
import * as metadata from "@cornerstonejs/metadata";

const RENDERING_ENGINE_ID = "ocelliOracleEcg";
const LEGACY_ID = "ecg-legacy";
const NEXT_ID = "ecg-next";

/**
 * Painted over a viewport canvas immediately before its draw, the same
 * discipline as app.mjs's sentinel. A blank canvas reads back perfectly, so
 * "the pixels came back" is not the same claim as "something was drawn". If
 * the viewport does not overwrite the canvas, the readback is still this
 * colour and the driver refuses the row.
 */
const SENTINEL = [255, 0, 255, 255];

const state = {
  engine: null,
  legacy: null,
  next: null,
};

// ---------------------------------------------------------------------------

function base64ToBytes(base64) {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

function paintSentinel(canvas) {
  const context = canvas.getContext("2d");
  context.fillStyle = `rgba(${SENTINEL[0]},${SENTINEL[1]},${SENTINEL[2]},1)`;
  context.fillRect(0, 0, canvas.width, canvas.height);
}

function onceRendered(element, timeoutMs) {
  return new Promise((resolve, reject) => {
    const timer = window.setTimeout(() => {
      element.removeEventListener(Enums.Events.IMAGE_RENDERED, handler);
      reject(
        new Error(`no ${Enums.Events.IMAGE_RENDERED} within ${timeoutMs} ms`),
      );
    }, timeoutMs);
    const handler = () => {
      window.clearTimeout(timer);
      element.removeEventListener(Enums.Events.IMAGE_RENDERED, handler);
      resolve();
    };
    element.addEventListener(Enums.Events.IMAGE_RENDERED, handler);
  });
}

/**
 * Per-row colour classification of the drawn canvas.
 *
 * Trace white is #ffffff, the baseline brown is #7f4c00, the labels are
 * #ffff00 and the grid colours carry no green channel (ECG_RENDERING_COLORS,
 * ECGUtilities.js lines 5 to 12). The brown test accepts the antialiased
 * blends of the baseline against both the black background and the white
 * trace that runs along it, which keep the r greater than g greater than b
 * ordering the brown family has, and rejects the grid reds (green 0), the
 * yellow labels and the grey antialiasing of white on black. Each row also
 * records the first and last white column, which is the x anchor the driver
 * asserts the plateau's start column and the trace's end against: a
 * horizontally shifted draw leaves every row band where it was and moves
 * these.
 */
function scanCanvas(canvas) {
  const context = canvas.getContext("2d");
  const { width, height } = canvas;
  const image = context.getImageData(0, 0, width, height);
  const data = image.data;
  const rows = [];
  let sentinel = 0;
  for (let y = 0; y < height; y += 1) {
    let white = 0;
    let brown = 0;
    let yellow = 0;
    let firstWhite = null;
    let lastWhite = null;
    for (let x = 0; x < width; x += 1) {
      const index = (y * width + x) * 4;
      const r = data[index];
      const g = data[index + 1];
      const b = data[index + 2];
      if (
        r === SENTINEL[0] &&
        g === SENTINEL[1] &&
        b === SENTINEL[2] &&
        data[index + 3] === SENTINEL[3]
      ) {
        sentinel += 1;
      } else if (r >= 240 && g >= 240 && b >= 240) {
        white += 1;
        if (firstWhite === null) {
          firstWhite = x;
        }
        lastWhite = x;
      } else if (r > 40 && r > g && g > b) {
        brown += 1;
      } else if (r > 200 && g > 200 && b < 100) {
        yellow += 1;
      }
    }
    rows.push({ white, brown, yellow, firstWhite, lastWhite });
  }
  return { width, height, rows, sentinel };
}

function readWaveformData(waveformData) {
  if (!waveformData) {
    return null;
  }
  return {
    numberOfSamples: waveformData.numberOfSamples ?? null,
    numberOfChannels: waveformData.numberOfChannels ?? null,
    samplingFrequency: waveformData.samplingFrequency ?? null,
    channels: (waveformData.channels ?? []).map((channel) => ({
      name: channel.name ?? null,
      min: channel.min ?? null,
      max: channel.max ?? null,
      length: channel.data?.length ?? null,
      first: channel.data?.[0] ?? null,
      mid: channel.data?.[500] ?? null,
    })),
  };
}

function readImageData(volume) {
  if (!volume) {
    return null;
  }
  return {
    dimensions: Array.isArray(volume.dimensions) ? volume.dimensions : null,
    hasScalarData: "scalarData" in volume,
    scalarDataLength: volume.scalarData?.length ?? null,
    scalarDataType: volume.scalarData?.constructor?.name ?? null,
    modality: volume.metadata?.Modality ?? null,
  };
}

// ---------------------------------------------------------------------------

async function ready(setup) {
  const { width, height, wasmBasePath } = setup;

  // The per-render console capture. The page collects console inside its own
  // renderRow rather than the driver collecting it between evaluate calls,
  // so a message emitted before the render's settle completes is attributed
  // to that render. One deferred past the settle can land in a later
  // render's capture. The original methods still
  // run, so the page's console output is unchanged.
  window.__oracleEcgConsole = [];
  for (const level of ["log", "info", "warn", "error", "debug"]) {
    const original = window.console[level].bind(window.console);
    window.console[level] = (...args) => {
      window.__oracleEcgConsole.push({
        type: level,
        text: args.map((part) => String(part)).join(" "),
      });
      original(...args);
    };
  }

  coreInit();
  dicomImageLoader.init({
    maxWebWorkers: 1,
    wasmBasePath,
  });

  const host = document.getElementById("viewport");
  state.engine = new RenderingEngine(RENDERING_ENGINE_ID);
  const cells = {};
  for (const [id, type] of [
    [LEGACY_ID, Enums.ViewportType.ECG],
    [NEXT_ID, Enums.ViewportType.ECG_NEXT],
  ]) {
    const cell = document.createElement("div");
    cell.style.width = `${width}px`;
    cell.style.height = `${height}px`;
    host.appendChild(cell);
    state.engine.enableElement({
      viewportId: id,
      type,
      element: cell,
      defaultOptions: { background: [0, 0, 0] },
    });
    cells[id] = cell;
  }
  state.legacy = state.engine.getViewport(LEGACY_ID);
  state.next = state.engine.getViewport(NEXT_ID);

  // The drawn lane labels, captured the way the showcase test captures its
  // thumbnail text (waveform.mjs lines 75 to 81): an instrumented fillText
  // that records the text and its canvas-space position. The prototype is
  // reached from an instance, so the page never names the constructor.
  const probe = document.createElement("canvas").getContext("2d");
  const drawPrototype = Object.getPrototypeOf(probe);
  const originalFillText = drawPrototype.fillText;
  drawPrototype.fillText = function (...args) {
    const matrix = this.getTransform();
    const x = args[1];
    const y = args[2];
    const px = matrix.a * x + matrix.c * y + matrix.e;
    const py = matrix.b * x + matrix.d * y + matrix.f;
    let viewportId = null;
    if (this.canvas === state.legacy?.getCanvas()) viewportId = LEGACY_ID;
    if (this.canvas === state.next?.canvas) viewportId = NEXT_ID;
    window.__oracleEcgLabels.push({ viewportId, text: String(args[0]), px, py });
    return Reflect.apply(originalFillText, this, args);
  };
  window.__oracleEcgLabels = [];

  return {
    versions: {
      cornerstoneCore: coreVersion,
      metadataPackage: metadata.version,
      userAgent: navigator.userAgent,
      devicePixelRatio: window.devicePixelRatio,
    },
  };
}

// ---------------------------------------------------------------------------

function recordModule(module) {
  if (!module) {
    return null;
  }
  return {
    keys: Object.keys(module).sort(),
    numberOfWaveformChannels: module.numberOfWaveformChannels ?? null,
    numberOfWaveformSamples: module.numberOfWaveformSamples ?? null,
    samplingFrequency: module.samplingFrequency ?? null,
    waveformBitsAllocated: module.waveformBitsAllocated ?? null,
    waveformSampleInterpretation: module.waveformSampleInterpretation ?? null,
    channelCodeMeanings: (module.channelDefinitionSequence ?? []).map(
      (channel) => channel?.channelSourceSequence?.codeMeaning ?? null,
    ),
    hasWaveformData: Boolean(module.waveformData?.retrieveBulkData),
    sopInstanceUID: module.sopInstanceUID ?? null,
    sopClassUID: module.sopClassUID ?? null,
  };
}

function recordCalibration(calibration) {
  const region = calibration?.sequenceOfUltrasoundRegions?.[0] ?? null;
  if (!region) {
    return null;
  }
  return {
    physicalDeltaX: region.physicalDeltaX ?? null,
    physicalDeltaY: region.physicalDeltaY ?? null,
    regionLocationMaxX1: region.regionLocationMaxX1 ?? null,
    regionLocationMaxY1: region.regionLocationMaxY1 ?? null,
    referencePixelY0: region.referencePixelY0 ?? null,
  };
}

async function renderRow(request) {
  const { id, base64, runNext } = request;
  const bytes = base64ToBytes(base64);
  const observation = { id, imageId: `ecg-oracle:${id}` };
  // This render call's own console window: cleared here, read in the finally
  // below, so nothing printed between render calls is attributed to a record.
  window.__oracleEcgConsole.length = 0;

  try {
    // The NATURALIZED add path (metaData.js lines 100 to 102 through
    // naturalizedHandlers.js lines 46 to 56): one Part 10 buffer per distinct
    // image id. The driver asserts id uniqueness before the run, so records
    // sharing a SOP Instance UID do not alias in the metadata store.
    await metadata.utilities.addDicomPart10Instance(
      observation.imageId,
      bytes,
    );
    const naturalized =
      metadata.metaData.get(
        metadata.Enums.MetadataModules.NATURALIZED,
        observation.imageId,
      ) ?? null;
    observation.isEcgInstance = naturalized
      ? metadata.isEcgInstance(naturalized)
      : null;
    observation.naturalizedKeys = naturalized
      ? Object.keys(naturalized).sort()
      : null;
    observation.ecgModule = recordModule(
      metadata.metaData.get(
        metadata.Enums.MetadataModules.ECG,
        observation.imageId,
      ),
    );
    observation.calibration = recordCalibration(
      metadata.metaData.get(
        metadata.Enums.MetadataModules.CALIBRATION,
        observation.imageId,
      ),
    );

    // The legacy pass: sentinel, then setEcg, which draws synchronously
    // through renderFrame (RenderingEngine/ECGViewport.js lines 176 to 195).
    const legacyCanvas = state.legacy.getCanvas();
    paintSentinel(legacyCanvas);
    window.__oracleEcgLabels.length = 0;
    const legacyRendered = onceRendered(state.legacy.element, 10000);
    await state.legacy.setEcg(observation.imageId);
    await legacyRendered;
    observation.legacy = {
      type: state.legacy.type,
      constructorName: state.legacy.constructor.name,
      // The draw's own recorded geometry: ecgWidth and ecgHeight from
      // setEcg, channelScale from computeChannelScale and the
      // worldToCanvasRatio from refreshRenderValues. The driver's expected
      // row bands use the recorded ratio, because the stroke lineWidths are
      // world units scaled by the transform.
      geometry: {
        ecgWidth: state.legacy.ecgWidth ?? null,
        ecgHeight: state.legacy.ecgHeight ?? null,
        channelScale: state.legacy.channelScale ?? null,
        renderRatio: state.legacy.getWorldToCanvasRatio?.() ?? null,
      },
      visibleChannels: state.legacy.getVisibleChannels(),
      waveformData: readWaveformData(state.legacy.getWaveformData()),
      imageData: readImageData(state.legacy.getImageData()),
      scan: scanCanvas(legacyCanvas),
      labels: window.__oracleEcgLabels
        .filter((entry) => entry.viewportId === LEGACY_ID)
        .map((entry) => ({
          text: entry.text,
          px: Math.round(entry.px * 100) / 100,
          py: Math.round(entry.py * 100) / 100,
        })),
    };

    // The ECG_NEXT confirmation pass, requested for one record (AC11): the
    // generic viewport through setDisplaySets, whose id falls back to itself
    // (genericViewportDisplaySetAccess.js lines 51 to 63), and the direct
    // getImageData read (GenericViewport/ECG/ECGViewport.js lines 196 to 227).
    if (runNext) {
      const nextCanvas = state.next.canvas;
      paintSentinel(nextCanvas);
      const nextRendered = onceRendered(state.next.element, 10000);
      await state.next.setDisplaySets({ displaySetId: observation.imageId });
      await nextRendered;
      observation.ecgNext = {
        type: state.next.type,
        constructorName: state.next.constructor.name,
        waveformData: readWaveformData(state.next.getWaveformData()),
        imageData: readImageData(state.next.getImageData()),
        scan: scanCanvas(nextCanvas),
        labels: window.__oracleEcgLabels
          .filter((entry) => entry.viewportId === NEXT_ID)
          .map((entry) => ({ text: entry.text, px: entry.px, py: entry.py })),
      };
    }
    observation.outcome = "drawn";
  } catch (error) {
    observation.outcome = "refused";
    observation.error = String(error?.message ?? error);
  } finally {
    // Settle round trip before this capture closes: a task the render
    // deferred (a setTimeout cleanup in the draw path, for example) fires
    // while the window is still open, so a message printed after the draw
    // belongs to this record's console and not to no record's. Timers
    // scheduled during the render run before this resolve.
    await new Promise((resolve) => window.setTimeout(resolve, 0));
    observation.console = window.__oracleEcgConsole.map((message) => ({
      type: message.type,
      text: message.text,
    }));
  }
  return observation;
}

async function render(request) {
  try {
    return await renderRow(request);
  } catch (error) {
    return {
      id: request.id,
      outcome: "internal",
      error: String(error?.message ?? error),
    };
  }
}

window.__oracleEcg = { ready, render };
window.__oracleEcgLoaded = true;
