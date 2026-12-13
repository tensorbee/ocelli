import { describe, expect, it } from "vitest";

import * as core from "./index.js";
import { coreAvailable, VERSION } from "./index.js";

/**
 * The runtime surface `@ocelli/core` publishes, typed in by hand.
 *
 * **The list is here and not derived from `index.ts`, which is the whole
 * point.** A list built from the module under test moves with it and asserts
 * nothing. Measured in the S03 sprint review's tenth pass, before this list
 * existed: deleting the `writeFrame` or the `readEvent` export from `index.ts`
 * left `npx eslint .`, `npx tsc` and `npx vitest run` all at 0, and
 * `scripts/package_check.py`'s out-of-workspace consumer exercises only
 * `VERSION`, `coreAvailable` and the component export, so nothing anywhere
 * noticed. `bulk.test.ts` and `ring.test.ts` both give "it ships from the
 * published index" as the reason they matter, and that fact was held by no
 * check.
 *
 * Only value exports are observable here. Type-only exports are erased
 * before this runs, and `npx tsc` is what watches those.
 *
 * Adding an export is a deliberate act, so adding a line here is the cost of
 * publishing one.
 */
const PUBLISHED: readonly string[] = [
  // ./bulk.js, HLD 17.2 and section 24
  "acceptTransferredFrame",
  "contentId",
  "exportDecodedFrame",
  "transferredFrameMessage",
  "holdSessionBytes",
  "sessionBulkSink",
  "writeDicomwebResponse",
  "writeFrame",
  "writeCommands",
  "writeStack",
  // ./frame-cache.js, F-231
  "frameResident",
  "releaseFrame",
  "releaseSeries",
  "releaseStudy",
  "requestFramePressure",
  "setFrameBudget",
  "showResident",
  // ./dicomweb.js, PS3.18 sections 9.1.2, 10.4, and 10.6
  "DicomwebClient",
  "DicomwebError",
  "postWadoInstance",
  // ./dicomweb-viewer.js, F-245
  "DicomwebProvider",
  // ./ocelli-error.js, shell string codes
  "OcelliError",
  // ./ring.js, HLD 17.3
  "drainRing",
  "readEvent",
  "HEADER_BYTES",
  // ./generated.js, F-104, from crates/ocelli-viewport/src/boundary.rs
  "COLORMAP_BYTE",
  "COMMAND_ID",
  "COMMAND_PAYLOAD_BYTES",
  "EVENT_HEADER_BYTES",
  "EVENT_KIND_OFFSET",
  "EVENT_PAYLOAD_BYTES",
  "EVENT_PAYLOAD_OFFSET",
  "EVENT_RING_CAPACITY_OFFSET",
  "EVENT_RING_DROPPED_OFFSET",
  "EVENT_RING_PENDING_OFFSET",
  "EVENT_RING_TAIL_OFFSET",
  "EVENT_SEQ_OFFSET",
  "EVENT_STRIDE",
  "EVENT_VIEWPORT_OFFSET",
  "FLAG_ERROR",
  "FLAG_INVERT",
  "FLAG_LOADING",
  "FLAG_REFINING",
  "INVERT_BYTE",
  "PRESET_BYTE",
  "RING_EVENT_KIND",
  "STACK_COMMANDS",
  "STATE_CAMERA_COMPONENT_BYTES",
  "STATE_CAMERA_COMPONENTS",
  "STATE_CAMERA_OFFSET",
  "STATE_FLAGS_OFFSET",
  "STATE_NUM_SLICES_OFFSET",
  "STATE_PADDING_OFFSET",
  "STATE_SLICE_INDEX_OFFSET",
  "STATE_VOI_CENTER_OFFSET",
  "STATE_VOI_WIDTH_OFFSET",
  "VIEWPORT_STATE_BYTES",
  "VOI_FUNCTION_BYTE",
  // ./commands.js, F-101
  "packCommands",
  "packPointerFrame",
  "sessionCommandSink",
  "submitCommands",
  // ./errors.js, HLD 23
  "decodeRecord",
  "describeError",
  "ERROR_CODE",
  "LOG_LEVEL",
  "RECORD_BYTES",
  "SEVERITY",
  // ./panic.js, HLD 23
  "PANIC_FALLBACK_CODE",
  "PANIC_HEADER_BYTES",
  "PANIC_MAGIC",
  "PANIC_MESSAGE_CAPACITY",
  "PANIC_RECORD_BYTES",
  "PANIC_RECORD_VERSION",
  "readPanicRecord",
  // ./fatal.js, HLD 23
  "CORE_OK",
  "fatalFromPanic",
  "isUsable",
  "nextStatus",
  // ./capabilities.js, HLD 7 and deviation D-07
  "SIMD128_PROBE_MODULE",
  "moduleValidates",
  "sharedMemoryAvailable",
  "wasmSimd128Supported",
  // ./viewport.js, HLD 17.4 and the stack command set
  "CAMERA_COMPONENTS",
  "COLORMAPS",
  "INVERT",
  "TIER_AVAILABILITY",
  "TIER_C_DRAWING",
  // ./video.js, F-241
  "VIDEO_ERROR_CODES",
  "VideoControlRefused",
  "VideoError",
  "VideoSource",
  "loadVideo",
  "readMetadata",
  "VIEWPORT_STATE_FIELDS",
  "VOI_FUNCTIONS",
  "WINDOW_PRESETS",
  "readViewportState",
  "viewportId",
  // ./tools.js, F-068
  "POINTER_BUTTONS",
  "POINTER_MODIFIERS",
  "TOOL_MODES",
  "TOOL_REFUSALS",
  "createToolRegistry",
  // ./pointer.js, F-069
  "DISPATCH_REASONS",
  "createPointerDispatch",
  // ./manipulation.js, F-087
  "MANIPULATION_TOOLS",
  "stackDrag",
  "windowDrag",
  "windowRegion",
  // ./orientation.js, F-090
  "ROTATION_TOOLS",
  "orientationQuadrant",
  "rotationDrag",
  // ./magnify.js, F-091
  "magnifyCircle",
  "orientationMarker",
  "scaleLength",
  // ./intersection.js, F-089
  "overlayGrid",
  "segmentationIntersection",
  "sliceIntersection",
  // ./crop.js, F-092
  "cropDrag",
  "cropPlanes",
  // ./sculpt.js, F-093, F-284 slice A2a and F-284 slice A2b
  "eraseNearest",
  "markNearGeometry",
  "mipIndex",
  "sculptExternal",
  "sculptPush",
  "sculptVertex",
  // ./sr.js, F-094
  "contentTree",
  "provenanceItems",
  // ./annotation-state.js, F-095
  "annotationsForFrame",
  "createAnnotationState",
  "putAnnotation",
  "redoAnnotation",
  "undoAnnotation",
  // ./annotation-state.js, F-284 slice A1
  "ANNOTATION_HISTORY_CAP",
  "putAnnotations",
  "refreshAnnotations",
  "removeAnnotation",
  // ./measurement-persist.js, F-096
  "loadMeasurements",
  "persistMeasurements",
  // ./tid1500.js, F-097
  "readTid1500",
  "writeTid1500",
  // ./tid1500.js, F-215
  "readTid1500Groups",
  "writeTid1500Groups",
  // ./tid2010.js, F-196
  "readKeyObject",
  "writeKeyObject",
  // ./tid2010.js, F-215
  "readKeyObjects",
  "writeKeyObjects",
  // ./secondary-capture.js, F-196
  "readSecondaryCapture",
  "writeRenderedSecondaryCapture",
  "writeSecondaryCapture",
  // ./seam.js, F-105
  "disableElement",
  "dispatchOnElement",
  "enableElement",
  // ./alongside.js, F-106
  "attachSideBySide",
  // ./flag.js, F-107
  "enableFlagged",
  "kindEnabled",
  "setKindEnabled",
  // ./shadow.js, F-109
  "shadowDivergence",
  // ./pool.js, F-112
  "DEFAULT_DECODE_WORKERS",
  "MAX_DECODE_WORKERS",
  "openDecodePool",
  "threadingEscalation",
  // ./frame-facts.js and ./stack-workers.js, F-300
  "FRAME_FACTS_BYTES",
  "readFrameFacts",
  "openStackDecodePool",
  // ./stack-workers.js, F-303
  "INCUMBENT_PET_WINDOW",
  // ./stack-view.js, F-301
  "createStackView",
  // ./stack-view.js, F-305
  "elementToImage",
  "imageToElement",
  // ./matrix.js, F-114
  "certifyRow",
  // ./startup.js, F-111
  "startupArtifact",
  "summariseColdStart",
  "summariseFirstFrame",
  // ./keys.js, F-115
  "keyAction",
  // ./playbook.js, F-116
  "nextMigrationKind",
  // ./release.js, F-117
  "mayClaimStable",
  "removalMinorsRemaining",
  // ./provenance.js, F-118
  "classifyProvenance",
  // ./migrate.js, F-108
  "rewriteListenerNames",
  // ./cursor.js, F-072
  "COMMAND_CURSORS",
  "CURSOR_PHASES",
  "createCursorController",
  "createToolState",
  // ./annotation.js, F-071
  "ANNOTATION_REFUSALS",
  "createAnnotationLayer",
  // ./crosshair.js, F-088
  "crosshairLines",
  "referenceCursor",
  "referenceLines",
  // ./marks.js, F-078
  "MARK_REFUSALS",
  "arrowMark",
  "etdrsMarks",
  "etdrsRegion",
  "keyImageMark",
  "labelMark",
  // ./marks.js, F-263, the spline control point distances and lookup
  "SPLINE_ADD_DISTANCE_PX",
  "SPLINE_DELETE_DISTANCE_PX",
  "nearestControlPointIndex",
  // ./snapshot.js, F-050
  "SNAPSHOT_ERROR",
  "SNAPSHOT_MAGIC",
  "SNAPSHOT_VERSION",
  "parseSnapshot",
  "restoreSessionSnapshot",
  "sessionSnapshot",
  "sessionSnapshotError",
  // ./events.js, F-103
  "CORNERSTONE_EVENT_COUNT",
  "CORNERSTONE_EVENT_MAP",
  "EVENT_DELIVERY",
  "OCELLI_EVENTS",
  "UNMAPPED_EVENTS",
  "decodeNamedEvent",
  // ./conformance.js, F-225
  "readConformanceReport",
  "CONFORMANCE_RULES",
  "CONFORMANCE_SCOPE",
  "SOP_CLASS_NOTES",
  // ./waveform.js, F-265 reviewed shared API and shared drawing preflight
  "WAVEFORM_MAX_SAMPLES",
  "WaveformRecordError",
  "parseWaveformRecord",
  "defaultWaveformView",
  "prepareWaveform",
  "preflightWaveform",
  "drawWaveform",
  "columnExtremes",
  "paperGridPx",
  "timeGridPx",
  "readWaveformPoint",
  "caliperReadout",
  // this file
  "VERSION",
  "coreAvailable",
  "loadCore",
];

describe("@ocelli/core", () => {
  /**
   * The package version and the Rust workspace version are one number.
   * `docs/RELEASE.md` says the crates and the packages version together and
   * that a skew between them is not a supported configuration.
   *
   * This asserts the literal rather than reading `package.json`, for the same
   * reason `ocelli_version()`'s test in `crates/ocelli-wasm` asserts a
   * literal: comparing the constant against the file it was copied from
   * restates it, and passes whatever either says.
   *
   * `scripts/package_check.py` is what compares the two files. This is what
   * catches the constant drifting away from its own manifest.
   */
  it("declares the workspace version", () => {
    expect(VERSION).toBe("0.1.0");
  });

  /**
   * A caller that does not call `loadCore` still sees false. The wasm package
   * is a build artefact, so a clean import has no core. `load.test.ts` is
   * what flips the flag, and only after the initialiser returns.
   */
  it("reports no core until one is loaded", () => {
    expect(coreAvailable()).toBe(false);
  });

  /**
   * The published surface, both directions. A deleted export goes red because
   * the name is missing, and an added one goes red because it is not on the
   * list, so publishing something by accident is as visible as unpublishing
   * something by accident.
   */
  it("publishes exactly the runtime surface named above", () => {
    expect(Object.keys(core).sort()).toEqual([...PUBLISHED].sort());
  });

  /**
   * The two the boundary tests are about, named separately from the set.
   *
   * `bulk.test.ts` and `ring.test.ts` both cover HLD 17.2 and 17.3 on the
   * grounds that these ship from this index. The set assertion above already
   * covers the names, and this covers what they are: a `writeFrame` that
   * became a re-exported constant would satisfy the set and not this.
   */
  it("publishes bulk, DICOMweb, and event entry points as callables", () => {
    expect(typeof core.acceptTransferredFrame).toBe("function");
    expect(typeof core.exportDecodedFrame).toBe("function");
    expect(typeof core.transferredFrameMessage).toBe("function");
    expect(typeof core.writeDicomwebResponse).toBe("function");
    expect(typeof core.writeFrame).toBe("function");
    expect(typeof core.DicomwebClient).toBe("function");
    expect(typeof core.DicomwebError).toBe("function");
    expect(typeof core.readEvent).toBe("function");
  });

  /**
   * The remote video open's public contract, F-241. `openDicomweb` is a
   * method of the published `VideoSource` class, not a module export, and
   * `VideoDicomwebRequest` is type-only, so `npx tsc` is what watches it:
   * this assignment is the compile-time witness that the index publishes
   * the request shape the method consumes.
   */
  it("publishes the video source's raw observation methods", () => {
    expect(typeof core.VideoSource.prototype.readValue).toBe("function");
    expect(typeof core.VideoSource.prototype.regionStatistics).toBe("function");
  });

  it("publishes the video source's remote open contract", () => {
    expect(typeof core.VideoSource.prototype.openDicomweb).toBe("function");
    const request: core.VideoDicomwebRequest = {
      representation: "wado-uri",
      studiesServiceUrl: "https://dicom.example/api",
      wadoUriUrl: "https://dicom.example/wado",
      fetch: (input) => fetch(input),
      studyUid: "1.2.3",
      seriesUid: "1.2.3.4",
      instanceUid: "1.2.3.4.5",
    };
    void request;
  });
});
