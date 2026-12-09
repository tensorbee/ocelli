/**
 * A stack drawn into a `<div>` this component owns. F-301.
 *
 * The component holds no display state of its own. It calls `setStack`
 * when `entries` changes by value, `show` when `index` changes or after a
 * new stack, and `setDisplay` when `display` changes by value, so a new
 * array or object with the same values posts nothing. Prefetch and
 * `useFileVoiLut` are reached through `viewRef`.
 */

import { useEffect, useRef } from "react";
import type {
  ShowResult,
  StackDecodePool,
  StackDisplay,
  StackEntry,
  StackView,
} from "@ocelli/core";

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
}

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

  return <div ref={host} className={className} data-ocelli-stack-view="" />;
}
