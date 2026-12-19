/**
 * Refuse an own key an options object does not declare.
 *
 * Inherited keys are not configuration. A declared key whose value is
 * undefined is still that key. The lists below are complete for the type
 * they name, so a new field fails `npm run typecheck` until the list names it.
 */

import { OcelliError } from "./ocelli-error.js";
import type { DicomwebProviderOptions } from "./dicomweb-viewer.js";
import type { FrameCommitMeta, StackFrameKey } from "./bulk.js";
import type { CursorControllerOptions } from "./cursor.js";
import type {
  DicomwebBoundedDeliveryOptions,
  DicomwebClientOptions,
  QidoSearchOptions,
} from "./dicomweb.js";
import type { WadoInstanceRequest } from "./instance-bytes.js";
import type { PointerDispatchOptions } from "./pointer.js";
import type { ResidentFrameRequest } from "./frame-cache.js";
import type { RenderedSecondaryCapture, SecondaryCaptureRequest } from "./secondary-capture.js";
import type { KeyObjectRequest } from "./tid2010.js";
import type { VideoSourceOptions, VideoDicomwebRequest } from "./video.js";
import type {
  FrameSource,
  PercentileWindowRule,
  StackFetchOptions,
  StackModuleUrls,
  StackWorkerOptions,
} from "./stack-workers.js";
import type { StackDisplay, StackPoint, StackViewOptions, StackWindow } from "./stack-view.js";

const OPTION_TEXT_LIMIT = 64;

export const DICOMWEB_CLIENT_OPTION_KEYS = [
  "studiesServiceUrl",
  "wadoUriUrl",
  "fetch",
  "wasm",
  "sink",
  "cache",
] as const satisfies readonly (keyof DicomwebClientOptions)[];

type MissingDicomwebClient = Exclude<
  keyof DicomwebClientOptions,
  (typeof DICOMWEB_CLIENT_OPTION_KEYS)[number]
>;
const dicomwebClientComplete: [MissingDicomwebClient] extends [never] ? true : never = true;

export const DICOMWEB_BOUNDED_DELIVERY_OPTION_KEYS = [
  "studiesServiceUrl",
  "wadoUriUrl",
  "fetch",
  "cache",
  "maxResponseBytes",
  "receive",
  "wasm",
  "sink",
] as const satisfies readonly (keyof DicomwebBoundedDeliveryOptions)[];

type MissingDicomwebBoundedDelivery = Exclude<
  keyof DicomwebBoundedDeliveryOptions,
  (typeof DICOMWEB_BOUNDED_DELIVERY_OPTION_KEYS)[number]
>;
const dicomwebBoundedDeliveryComplete: [MissingDicomwebBoundedDelivery] extends [
  never,
]
  ? true
  : never = true;

export const DICOMWEB_PROVIDER_OPTION_KEYS = [
  "studiesServiceUrl",
  "wadoUriUrl",
  "fetch",
] as const satisfies readonly (keyof DicomwebProviderOptions)[];

type MissingDicomwebProvider = Exclude<
  keyof DicomwebProviderOptions,
  (typeof DICOMWEB_PROVIDER_OPTION_KEYS)[number]
>;
const dicomwebProviderComplete: [MissingDicomwebProvider] extends [never]
  ? true
  : never = true;

export const QIDO_SEARCH_OPTION_KEYS = [
  "filters",
  "includeFields",
  "limit",
  "offset",
  "fuzzyMatching",
  "signal",
] as const satisfies readonly (keyof QidoSearchOptions)[];

type MissingQidoSearch = Exclude<
  keyof QidoSearchOptions,
  (typeof QIDO_SEARCH_OPTION_KEYS)[number]
>;
const qidoSearchComplete: [MissingQidoSearch] extends [never] ? true : never = true;

export const POINTER_DISPATCH_OPTION_KEYS = [
  "registry",
  "groupId",
  "viewport",
  "target",
  "basis",
  "now",
] as const satisfies readonly (keyof PointerDispatchOptions)[];

type MissingPointerDispatch = Exclude<
  keyof PointerDispatchOptions,
  (typeof POINTER_DISPATCH_OPTION_KEYS)[number]
>;
const pointerDispatchComplete: [MissingPointerDispatch] extends [never] ? true : never = true;

export const CURSOR_CONTROLLER_OPTION_KEYS = [
  "registry",
  "groupId",
  "style",
  "cursors",
] as const satisfies readonly (keyof CursorControllerOptions)[];

type MissingCursorController = Exclude<
  keyof CursorControllerOptions,
  (typeof CURSOR_CONTROLLER_OPTION_KEYS)[number]
>;
const cursorControllerComplete: [MissingCursorController] extends [never] ? true : never = true;

export const WADO_INSTANCE_REQUEST_KEYS = [
  "studiesServiceUrl",
  "wadoUriUrl",
  "fetch",
  "studyUid",
  "seriesUid",
  "instanceUid",
  "post",
  "cache",
] as const satisfies readonly (keyof WadoInstanceRequest)[];

type MissingWadoInstance = Exclude<
  keyof WadoInstanceRequest,
  (typeof WADO_INSTANCE_REQUEST_KEYS)[number]
>;
const wadoInstanceComplete: [MissingWadoInstance] extends [never] ? true : never = true;

export const KEY_OBJECT_REQUEST_KEYS = [
  "title",
  "study",
  "series",
  "instance",
  "referencedClass",
  "referencedInstance",
] as const satisfies readonly (keyof KeyObjectRequest)[];

type MissingKeyObject = Exclude<
  keyof KeyObjectRequest,
  (typeof KEY_OBJECT_REQUEST_KEYS)[number]
>;
const keyObjectComplete: [MissingKeyObject] extends [never] ? true : never = true;

export const SECONDARY_CAPTURE_REQUEST_KEYS = [
  "study",
  "series",
  "instance",
  "columns",
  "rows",
  "pixels",
] as const satisfies readonly (keyof SecondaryCaptureRequest)[];

type MissingSecondaryCapture = Exclude<
  keyof SecondaryCaptureRequest,
  (typeof SECONDARY_CAPTURE_REQUEST_KEYS)[number]
>;
const secondaryCaptureComplete: [MissingSecondaryCapture] extends [never] ? true : never = true;

export const RENDERED_SECONDARY_CAPTURE_KEYS = [
  "sourceStudy",
  "sources",
  "series",
  "instance",
  "columns",
  "rows",
  "format",
  "pixelAspectRatio",
  "pixels",
  "identity",
] as const satisfies readonly (keyof RenderedSecondaryCapture)[];

type MissingRenderedSecondaryCapture = Exclude<
  keyof RenderedSecondaryCapture,
  (typeof RENDERED_SECONDARY_CAPTURE_KEYS)[number]
>;
const renderedSecondaryCaptureComplete: [MissingRenderedSecondaryCapture] extends [never]
  ? true
  : never = true;

export const FRAME_COMMIT_META_KEYS = [
  "viewport",
  "columns",
  "rows",
  "generation",
  "stackIndex",
  "stackEpoch",
  "content",
] as const satisfies readonly (keyof FrameCommitMeta)[];

type MissingFrameCommit = Exclude<
  keyof FrameCommitMeta,
  (typeof FRAME_COMMIT_META_KEYS)[number]
>;
const frameCommitComplete: [MissingFrameCommit] extends [never] ? true : never = true;

export const RESIDENT_FRAME_REQUEST_KEYS = [
  "index",
  "epoch",
  "content",
  "columns",
  "rows",
] as const satisfies readonly (keyof ResidentFrameRequest)[];

type MissingResidentFrame = Exclude<
  keyof ResidentFrameRequest,
  (typeof RESIDENT_FRAME_REQUEST_KEYS)[number]
>;
const residentFrameComplete: [MissingResidentFrame] extends [never] ? true : never = true;

export const STACK_FRAME_KEY_KEYS = [
  "series",
  "instance",
  "frame",
] as const satisfies readonly (keyof StackFrameKey)[];

type MissingStackFrameKey = Exclude<keyof StackFrameKey, (typeof STACK_FRAME_KEY_KEYS)[number]>;
const stackFrameKeyComplete: [MissingStackFrameKey] extends [never] ? true : never = true;

export const VIDEO_SOURCE_OPTION_KEYS = [
  "canvas",
  "moduleUrl",
  "mpeg2ModuleUrl",
  "stream",
  "instance",
  "dicomweb",
  "worker",
] as const satisfies readonly (keyof VideoSourceOptions)[];

type MissingVideoSource = Exclude<
  keyof VideoSourceOptions,
  (typeof VIDEO_SOURCE_OPTION_KEYS)[number]
>;
const videoSourceComplete: [MissingVideoSource] extends [never] ? true : never = true;

export const VIDEO_DICOMWEB_REQUEST_KEYS = [
  "representation",
  "studiesServiceUrl",
  "wadoUriUrl",
  "fetch",
  "cache",
  "studyUid",
  "seriesUid",
  "instanceUid",
  "signal",
] as const satisfies readonly (keyof VideoDicomwebRequest)[];

type MissingVideoDicomwebRequest = Exclude<
  keyof VideoDicomwebRequest,
  (typeof VIDEO_DICOMWEB_REQUEST_KEYS)[number]
>;
const videoDicomwebRequestComplete: [MissingVideoDicomwebRequest] extends [never]
  ? true
  : never = true;

export const STACK_WORKER_OPTION_KEYS = [
  "modules",
  "decodeWorkers",
  "defaultWindow",
  "ptWindow",
  "decodeWorker",
  "fetch",
] as const satisfies readonly (keyof StackWorkerOptions)[];

type MissingStackWorker = Exclude<keyof StackWorkerOptions, (typeof STACK_WORKER_OPTION_KEYS)[number]>;
const stackWorkerComplete: [MissingStackWorker] extends [never] ? true : never = true;

export const PERCENTILE_WINDOW_RULE_KEYS = [
  "upper",
  "sampleTarget",
  "minCount",
] as const satisfies readonly (keyof PercentileWindowRule)[];

type MissingPercentileWindowRule = Exclude<
  keyof PercentileWindowRule,
  (typeof PERCENTILE_WINDOW_RULE_KEYS)[number]
>;
const percentileWindowRuleComplete: [MissingPercentileWindowRule] extends [never] ? true : never = true;

export const STACK_MODULE_URL_KEYS = [
  "render",
  "decode",
] as const satisfies readonly (keyof StackModuleUrls)[];

type MissingStackModuleUrls = Exclude<keyof StackModuleUrls, (typeof STACK_MODULE_URL_KEYS)[number]>;
const stackModuleUrlsComplete: [MissingStackModuleUrls] extends [never] ? true : never = true;

export const STACK_FETCH_OPTION_KEYS = [
  "credentials",
  "headers",
  "cache",
] as const satisfies readonly (keyof StackFetchOptions)[];

type MissingStackFetch = Exclude<keyof StackFetchOptions, (typeof STACK_FETCH_OPTION_KEYS)[number]>;
const stackFetchComplete: [MissingStackFetch] extends [never] ? true : never = true;

export const FRAME_SOURCE_KEYS = [
  "url",
  "frame",
] as const satisfies readonly (keyof FrameSource)[];

type MissingFrameSource = Exclude<keyof FrameSource, (typeof FRAME_SOURCE_KEYS)[number]>;
const frameSourceComplete: [MissingFrameSource] extends [never] ? true : never = true;

/** F-301. `StackEntry` is `FrameSource`, so it shares that list. */
export const STACK_VIEW_OPTION_KEYS = [
  "pool",
  "frameBudgetBytes",
  "petInterpolation",
  "renderWorker",
] as const satisfies readonly (keyof StackViewOptions)[];

type MissingStackView = Exclude<keyof StackViewOptions, (typeof STACK_VIEW_OPTION_KEYS)[number]>;
const stackViewComplete: [MissingStackView] extends [never] ? true : never = true;

export const STACK_DISPLAY_KEYS = [
  "window",
  "invert",
  "zoom",
  "pan",
] as const satisfies readonly (keyof StackDisplay)[];

type MissingStackDisplay = Exclude<keyof StackDisplay, (typeof STACK_DISPLAY_KEYS)[number]>;
const stackDisplayComplete: [MissingStackDisplay] extends [never] ? true : never = true;

export const STACK_WINDOW_KEYS = [
  "center",
  "width",
  "fn",
] as const satisfies readonly (keyof StackWindow)[];

type MissingStackWindow = Exclude<keyof StackWindow, (typeof STACK_WINDOW_KEYS)[number]>;
const stackWindowComplete: [MissingStackWindow] extends [never] ? true : never = true;

/** `StackDisplay.pan`'s two fields. */
export const STACK_POINT_KEYS = ["x", "y"] as const satisfies readonly (keyof StackPoint)[];

type MissingStackPoint = Exclude<keyof StackPoint, (typeof STACK_POINT_KEYS)[number]>;
const stackPointComplete: [MissingStackPoint] extends [never] ? true : never = true;

/** True when every key list names every field of its type. */
export const OPTION_LISTS_COMPLETE =
  dicomwebClientComplete &&
  dicomwebBoundedDeliveryComplete &&
  qidoSearchComplete &&
  dicomwebProviderComplete &&
  pointerDispatchComplete &&
  cursorControllerComplete &&
  wadoInstanceComplete &&
  keyObjectComplete &&
  secondaryCaptureComplete &&
  renderedSecondaryCaptureComplete &&
  frameCommitComplete &&
  residentFrameComplete &&
  stackFrameKeyComplete &&
  videoSourceComplete &&
  videoDicomwebRequestComplete &&
  stackWorkerComplete &&
  percentileWindowRuleComplete &&
  stackModuleUrlsComplete &&
  stackFetchComplete &&
  frameSourceComplete &&
  stackViewComplete &&
  stackDisplayComplete &&
  stackWindowComplete &&
  stackPointComplete;

/** Type name to the keys `refuseUnknownOptions` allows for that type. */
export const OPTION_KEY_LISTS: Readonly<Record<string, readonly string[]>> = {
  DicomwebBoundedDeliveryOptions: DICOMWEB_BOUNDED_DELIVERY_OPTION_KEYS,
  DicomwebClientOptions: DICOMWEB_CLIENT_OPTION_KEYS,
  QidoSearchOptions: QIDO_SEARCH_OPTION_KEYS,
  DicomwebProviderOptions: DICOMWEB_PROVIDER_OPTION_KEYS,
  PointerDispatchOptions: POINTER_DISPATCH_OPTION_KEYS,
  CursorControllerOptions: CURSOR_CONTROLLER_OPTION_KEYS,
  WadoInstanceRequest: WADO_INSTANCE_REQUEST_KEYS,
  KeyObjectRequest: KEY_OBJECT_REQUEST_KEYS,
  SecondaryCaptureRequest: SECONDARY_CAPTURE_REQUEST_KEYS,
  RenderedSecondaryCapture: RENDERED_SECONDARY_CAPTURE_KEYS,
  FrameCommitMeta: FRAME_COMMIT_META_KEYS,
  ResidentFrameRequest: RESIDENT_FRAME_REQUEST_KEYS,
  StackFrameKey: STACK_FRAME_KEY_KEYS,
  VideoSourceOptions: VIDEO_SOURCE_OPTION_KEYS,
  VideoDicomwebRequest: VIDEO_DICOMWEB_REQUEST_KEYS,
  StackWorkerOptions: STACK_WORKER_OPTION_KEYS,
  PercentileWindowRule: PERCENTILE_WINDOW_RULE_KEYS,
  StackModuleUrls: STACK_MODULE_URL_KEYS,
  StackFetchOptions: STACK_FETCH_OPTION_KEYS,
  FrameSource: FRAME_SOURCE_KEYS,
  StackViewOptions: STACK_VIEW_OPTION_KEYS,
  StackDisplay: STACK_DISPLAY_KEYS,
  StackWindow: STACK_WINDOW_KEYS,
  StackEntry: FRAME_SOURCE_KEYS,
  "StackDisplay.pan": STACK_POINT_KEYS,
};

function shownKey(key: string | symbol): string {
  const text = typeof key === "symbol" ? String(key) : key;
  return text.length > OPTION_TEXT_LIMIT ? text.slice(0, OPTION_TEXT_LIMIT) : text;
}

/**
 * Throw when `value` is not an options object or carries an unknown own key.
 *
 * `keys` is the declared field list. A symbol is never a declared field.
 */
export function refuseUnknownOptions(
  owner: string,
  value: unknown,
  keys: readonly string[],
): void {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    throw new OcelliError("InvalidOptions", `${owner} is not an options object`);
  }
  for (const key of Reflect.ownKeys(value)) {
    if (typeof key === "string" && keys.includes(key)) {
      continue;
    }
    const option = shownKey(key);
    throw new OcelliError("UnknownOption", `${owner} has no option ${JSON.stringify(option)}`, {
      option,
    });
  }
}

