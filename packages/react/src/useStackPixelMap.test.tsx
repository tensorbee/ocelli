// @vitest-environment jsdom
/**
 * F-305. `useStackPixelMap` returns the view's current map, follows every
 * `onView` call, and unsubscribes on unmount and when the view changes. The
 * view is a recorder, so the test counts subscriptions and draws nothing.
 */
import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { StackPixelMap, StackView } from "@ocelli/core";

import { useStackPixelMap } from "./useStackPixelMap.js";

afterEach(() => {
  cleanup();
});

function mapOf(columns: number): StackPixelMap {
  return Object.freeze({
    rows: 2,
    columns,
    affine: Object.freeze({ a: 50, b: 0, c: 0, d: 50, e: 0, f: 0 }),
    scale: 50,
    generation: columns,
  });
}

function fakeView(initial: StackPixelMap | null) {
  let map = initial;
  const listeners = new Set<(next: StackPixelMap | null) => void>();
  const view = {
    pixelMap: () => map,
    onView(listener: (next: StackPixelMap | null) => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  } as unknown as StackView;
  return {
    view,
    present(next: StackPixelMap | null) {
      map = next;
      for (const listener of [...listeners]) listener(next);
    },
    listeners: () => listeners.size,
  };
}

describe("F-305, useStackPixelMap", () => {
  it("is null for no view, the current map for a view, and follows onView", () => {
    const first = fakeView(mapOf(4));
    const hook = renderHook(({ view }: { view: StackView | null }) => useStackPixelMap(view), {
      initialProps: { view: null as StackView | null },
    });
    expect(hook.result.current).toBeNull();
    hook.rerender({ view: first.view });
    expect(hook.result.current?.columns).toBe(4);
    expect(first.listeners()).toBe(1);
    act(() => first.present(mapOf(8)));
    expect(hook.result.current?.columns).toBe(8);
    act(() => first.present(null));
    expect(hook.result.current).toBeNull();
  });

  it("moves its subscription to a new view and drops it on unmount", () => {
    const first = fakeView(mapOf(4));
    const second = fakeView(mapOf(6));
    const hook = renderHook(({ view }: { view: StackView | null }) => useStackPixelMap(view), {
      initialProps: { view: first.view as StackView | null },
    });
    hook.rerender({ view: second.view });
    expect(first.listeners()).toBe(0);
    expect(second.listeners()).toBe(1);
    expect(hook.result.current?.columns).toBe(6);
    act(() => first.present(mapOf(10)));
    expect(hook.result.current?.columns).toBe(6);
    hook.unmount();
    expect(second.listeners()).toBe(0);
  });
});
