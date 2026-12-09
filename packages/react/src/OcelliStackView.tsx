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
  readonly onShown?: (result: ShowResult) => void;
  readonly viewRef?: (view: StackView | null) => void;
  /** F-305. Drawn above the canvas from the presented bitmap's map. */
  readonly overlay?: (map: StackPixelMap | null) => ReactNode;
}

const BOX: CSSProperties = { position: "relative", width: "100%", height: "100%" };
const FILL: CSSProperties = { width: "100%", height: "100%" };
const LAYER: CSSProperties = { position: "absolute", inset: 0, pointerEvents: "none" };

/** A value key: equal for equal values, whatever the object identity. */
function valueKey(value: unknown): string {
  return JSON.stringify(value);
}

export function OcelliStackView({
  pool,
  entries,
  index,
  display,
  className,
  frameBudgetBytes,
  onShown,
  viewRef,
  overlay,
}: OcelliStackViewProps) {
  const host = useRef<HTMLDivElement>(null);
  const view = useStackView(host, {
    pool,
    ...(frameBudgetBytes === undefined ? {} : { frameBudgetBytes }),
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

  const displayKey = valueKey(display);
  useEffect(() => {
    view?.setDisplay(latest.current.display);
  }, [view, displayKey]);

  const entriesKey = valueKey(entries);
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
