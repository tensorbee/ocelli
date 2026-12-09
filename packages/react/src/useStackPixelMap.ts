/**
 * The view's pixel map as React state. F-305.
 *
 * Subscribes through `onView` and reads `pixelMap()`, so a render sees the
 * map of the bitmap the render worker last presented, never the requested
 * display. Null while `view` is null, before the first presented frame and
 * after `clear()`. A new view moves the subscription, and unmount drops it.
 */

import { useCallback, useSyncExternalStore } from "react";
import type { StackPixelMap, StackView } from "@ocelli/core";

export function useStackPixelMap(view: StackView | null): StackPixelMap | null {
  const subscribe = useCallback(
    (notify: () => void) => (view === null ? () => undefined : view.onView(() => notify())),
    [view],
  );
  const read = useCallback(() => (view === null ? null : view.pixelMap()), [view]);
  return useSyncExternalStore(subscribe, read, read);
}
