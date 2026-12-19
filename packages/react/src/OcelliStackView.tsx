/**
 * A stack drawn into a `<div>` this component owns. F-301.
 *
 * The component holds no display state of its own. It calls `setStack`
 * when `entries` changes by value, `show` when `index` changes or after a
 * new stack, and `setDisplay` when `display` changes by value, so a new
 * array or object with the same values posts nothing. Prefetch and
 * `useFileVoiLut` are reached through `viewRef`.
 *
 * F-305. An outer `<div>` takes `className` and no inline style, so the
 * caller's class positions and sizes it, `absolute inset-0` included. Inside
 * it a `position: relative` box filling it holds the view's host, in flow
 * and filling the box, and after it the `overlay` layer, absolute over the
 * host. The layer paints above the canvas and sets `pointer-events: none`,
 * so the app opts each child in and its own handlers on an ancestor receive
 * every pointer event. `overlay` is
 * called with the map of the presented bitmap, null before the first frame
 * and after `clear()`. The host has no border or padding, so canvas CSS
 * pixels are the outer element's pixels.
 */

import { useEffect, useRef } from "react";
import type { CSSProperties, ReactNode } from "react";
import type {
  ShowResult,
  StackDecodePool,
  StackDisplay,
  StackEntry,
  StackPixelMap,
  StackView,
} from "@ocelli/core";

import { useStackPixelMap } from "./useStackPixelMap.js";
import { useStackView } from "./useStackView.js";

export interface OcelliStackViewProps {
  readonly pool: StackDecodePool;
  readonly entries: readonly StackEntry[];
  readonly index: number;
  readonly display: StackDisplay;
  readonly className?: string;
  readonly frameBudgetBytes?: number;
  /** Opt in to the Core stack view's linear sampling for monochrome PT. */
  readonly petInterpolation?: "linear";
  readonly onShown?: (result: ShowResult) => void;
  readonly viewRef?: (view: StackView | null) => void;
  /** F-305. Drawn above the canvas from the presented bitmap's map. */
  readonly overlay?: (map: StackPixelMap | null) => ReactNode;
}

const BOX: CSSProperties = { position: "relative", width: "100%", height: "100%" };
const FILL: CSSProperties = { width: "100%", height: "100%" };
const LAYER: CSSProperties = { position: "absolute", inset: 0, pointerEvents: "none" };

/** The value a key serialises for one option field. */
function fieldValue(field: unknown): unknown {
  if (field === null || typeof field === "string" || typeof field === "boolean") return field;
  if (field === undefined) return ["undefined"];
  if (typeof field === "number" && Number.isFinite(field)) return Object.is(field, -0) ? ["-0"] : field;
  return ["invalid"];
}

/**
 * True when `value` is a record whose own keys are all in `fields` and none of
 * them is a symbol. `getOwnPropertyNames` and `getOwnPropertySymbols` together
 * return exactly the key set `Reflect.ownKeys` does, and are much cheaper,
 * which matters because this runs for every entry on every render.
 */
function onlyFields(value: unknown, fields: readonly string[]): boolean {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  for (const name of Object.getOwnPropertyNames(value)) {
    if (!fields.includes(name)) return false;
  }
  return Object.getOwnPropertySymbols(value).length === 0;
}

const ENTRY_FIELDS: readonly string[] = ["url", "frame"];

interface StackKeyCache {
  readonly urls: readonly unknown[];
  readonly frames: readonly unknown[];
  readonly valid: readonly boolean[];
  readonly holes: readonly boolean[];
  readonly key: string;
}

/**
 * The key of one `entries` array as it last rendered, keyed by the array.
 *
 * The key is a pure function of each index's (url, frame, own-key validity)
 * triple, so a render whose signature matches the cached one returns the same
 * string without serialising anything. The signature is checked on every
 * render, never only when the array reference changes, so an array mutated in
 * place is still keyed by its new contents. A WeakMap keeps one cache per
 * array, so two views do not evict each other, and a dropped stack can be
 * collected.
 */
const stackKeys = new WeakMap<readonly StackEntry[], StackKeyCache>();

function stackValueKey(entries: readonly StackEntry[]): string {
  if (!Array.isArray(entries)) return "invalid";
  const length = entries.length;
  const cached = stackKeys.get(entries);
  if (cached !== undefined && cached.urls.length === length) {
    let same = true;
    for (let i = 0; i < length; i += 1) {
      // `map` visits an index only when `i in entries`, and a skipped hole
      // serialises as null.
      const present = i in entries;
      if (present !== cached.holes[i]) {
        same = false;
        break;
      }
      if (!present) continue;
      const entry = entries[i];
      if (!Object.is(entry?.url, cached.urls[i]) || !Object.is(entry?.frame, cached.frames[i]) ||
          onlyFields(entry, ENTRY_FIELDS) !== cached.valid[i]) {
        same = false;
        break;
      }
    }
    if (same) return cached.key;
  }
  const urls = new Array<unknown>(length);
  const frames = new Array<unknown>(length);
  const valid = new Array<boolean>(length);
  const holes = new Array<boolean>(length);
  const keys = new Array<string | null>(length);
  for (let i = 0; i < length; i += 1) {
    const present = i in entries;
    holes[i] = present;
    if (!present) {
      keys[i] = null;
      continue;
    }
    const entry = entries[i];
    const url = entry?.url;
    const frame = entry?.frame;
    const ok = onlyFields(entry, ENTRY_FIELDS);
    urls[i] = url;
    frames[i] = frame;
    valid[i] = ok;
    keys[i] = ok ? JSON.stringify([fieldValue(url), fieldValue(frame)]) : "invalid";
  }
  const key = JSON.stringify(keys);
  stackKeys.set(entries, { urls, frames, valid, holes, key });
  return key;
}

const DISPLAY_FIELDS: readonly string[] = ["window", "invert", "zoom", "pan"];
const WINDOW_FIELDS: readonly string[] = ["center", "width", "fn"];
const PAN_FIELDS: readonly string[] = ["x", "y"];

interface DisplayKeyCache {
  readonly window: unknown;
  readonly pan: unknown;
  readonly invert: unknown;
  readonly zoom: unknown;
  readonly center: unknown;
  readonly width: unknown;
  readonly fn: unknown;
  readonly x: unknown;
  readonly y: unknown;
  readonly displayValid: boolean;
  readonly windowValid: boolean;
  readonly panValid: boolean;
  readonly key: string;
}

/** The display's key as it last rendered, keyed by the display object. */
const displayKeys = new WeakMap<StackDisplay, DisplayKeyCache>();

function displayValueKey(display: StackDisplay): string {
  const window = display?.window;
  const pan = display?.pan;
  const center = window?.center;
  const width = window?.width;
  const fn = window?.fn;
  const invert = display?.invert;
  const zoom = display?.zoom;
  const x = pan?.x;
  const y = pan?.y;
  const displayValid = onlyFields(display, DISPLAY_FIELDS);
  const windowValid = window !== null && onlyFields(window, WINDOW_FIELDS);
  const panValid = onlyFields(pan, PAN_FIELDS);
  const keyable = display !== null && typeof display === "object";
  const cached = keyable ? displayKeys.get(display) : undefined;
  if (cached !== undefined &&
      Object.is(cached.window, window) && Object.is(cached.pan, pan) &&
      Object.is(cached.invert, invert) && Object.is(cached.zoom, zoom) &&
      Object.is(cached.center, center) && Object.is(cached.width, width) &&
      Object.is(cached.fn, fn) && Object.is(cached.x, x) && Object.is(cached.y, y) &&
      cached.displayValid === displayValid && cached.windowValid === windowValid &&
      cached.panValid === panValid) {
    return cached.key;
  }
  const windowKey = window === null
    ? null
    : windowValid
      ? JSON.stringify([fieldValue(center), fieldValue(width), fieldValue(fn)])
      : "invalid";
  const panKey = panValid ? JSON.stringify([fieldValue(x), fieldValue(y)]) : "invalid";
  const key = displayValid
    ? JSON.stringify([fieldValue(windowKey), fieldValue(invert), fieldValue(zoom), fieldValue(panKey)])
    : "invalid";
  if (keyable) {
    displayKeys.set(display, {
      window, pan, invert, zoom, center, width, fn, x, y, displayValid, windowValid, panValid, key,
    });
  }
  return key;
}

export function OcelliStackView({
  pool,
  entries,
  index,
  display,
  className,
  frameBudgetBytes,
  petInterpolation,
  onShown,
  viewRef,
  overlay,
}: OcelliStackViewProps) {
  const host = useRef<HTMLDivElement>(null);
  const view = useStackView(host, {
    pool,
    ...(frameBudgetBytes === undefined ? {} : { frameBudgetBytes }),
    ...(petInterpolation === undefined ? {} : { petInterpolation }),
  });
  const latest = useRef({ onShown, viewRef, display, entries });
  useEffect(() => {
    latest.current = { onShown, viewRef, display, entries };
  });

  useEffect(() => {
    if (view === null) {
      return;
    }
    const ref = latest.current.viewRef;
    ref?.(view);
    return () => ref?.(null);
  }, [view]);

  const displayKey = displayValueKey(display);
  useEffect(() => {
    view?.setDisplay(latest.current.display);
  }, [view, displayKey]);

  const entriesKey = stackValueKey(entries);
  useEffect(() => {
    view?.setStack(latest.current.entries);
  }, [view, entriesKey]);

  useEffect(() => {
    if (view === null || index >= view.length) {
      return;
    }
    let live = true;
    void view.show(index).then((result) => {
      if (live) latest.current.onShown?.(result);
    });
    return () => {
      live = false;
    };
  }, [view, entriesKey, index]);

  const map = useStackPixelMap(view);

  return (
    <div className={className}>
      <div style={BOX}>
        <div ref={host} style={FILL} data-ocelli-stack-view="" />
        {overlay === undefined ? null : (
          <div style={LAYER} data-ocelli-stack-overlay="">
            {overlay(map)}
          </div>
        )}
      </div>
    </div>
  );
}
