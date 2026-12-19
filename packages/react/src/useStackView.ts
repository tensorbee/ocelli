/**
 * React binding for one `StackView`. F-301.
 *
 * The hook creates one view on the host element after the first commit and
 * destroys it on unmount, so a re-render never recreates the view or loses
 * its frame cache. A new `pool`, `frameBudgetBytes`, `petInterpolation` or `renderWorker`
 * replaces the view, since each is fixed at `createStackView`. The view is
 * null before the first commit and after unmount.
 *
 * The view exists only after commit, so it is published through a small
 * store read with `useSyncExternalStore`, never a state update inside the
 * effect.
 */

import { useEffect, useState, useSyncExternalStore } from "react";
import type { RefObject } from "react";
import { createStackView } from "@ocelli/core";
import type { StackView, StackViewOptions } from "@ocelli/core";

interface ViewStore {
  readonly get: () => StackView | null;
  readonly set: (view: StackView | null) => void;
  readonly subscribe: (listener: () => void) => () => void;
}

function viewStore(): ViewStore {
  let current: StackView | null = null;
  const listeners = new Set<() => void>();
  return {
    get: () => current,
    set(view) {
      current = view;
      for (const listener of listeners) listener();
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}

export function useStackView(
  host: RefObject<HTMLElement | null>,
  options: StackViewOptions,
): StackView | null {
  const [store] = useState(viewStore);
  const { pool, frameBudgetBytes, petInterpolation, renderWorker } = options;
  useEffect(() => {
    const element = host.current;
    if (element === null) {
      return;
    }
    const created = createStackView(element, {
      pool,
      ...(frameBudgetBytes === undefined ? {} : { frameBudgetBytes }),
      ...(petInterpolation === undefined ? {} : { petInterpolation }),
      ...(renderWorker === undefined ? {} : { renderWorker }),
    });
    store.set(created);
    return () => {
      created.destroy();
      store.set(null);
    };
  }, [store, host, pool, frameBudgetBytes, petInterpolation, renderWorker]);
  return useSyncExternalStore(store.subscribe, store.get, store.get);
}
