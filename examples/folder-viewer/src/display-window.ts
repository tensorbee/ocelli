export { canonicalRoomSource, connectRemoteRoom } from "./remote-room.js";
export { connectDisplayPresence } from "./display-presence.js";
export { connectSharedAnnotations } from "./shared-annotations.js";
import type { DisplaySessionTicket } from "./display-session.js";
export { connectDisplaySession, displayRoomSeed, loadAnnotationReplica, loadDisplayReplica, samePresentation } from "./display-session.js";
export { manageDisplayReport } from "./display-report.js";

export type ManagedScreen = Screen & EventTarget & {
  readonly label: string;
  readonly isPrimary: boolean;
  readonly left: number;
  readonly top: number;
  readonly availLeft: number;
  readonly availTop: number;
  readonly devicePixelRatio: number;
};
export type Details = EventTarget & {
  readonly screens: readonly ManagedScreen[];
  readonly currentScreen: ManagedScreen;
};
type Source = {
  readonly files: readonly File[];
  readonly mode: string;
  readonly session?: DisplaySessionTicket;
  readonly selected: { readonly file: File; readonly frame: number };
};
type Bounds = { left: number; top: number; width: number; height: number };
type Placement = Bounds & { screen: string };
type Layout = { version: 1; screens: string[]; windows: Placement[] };
type Pending = {
  source: Source | null;
  current: () => boolean;
  connect?: (current: () => boolean) => Promise<DisplaySessionTicket | false>;
  screen: string;
  requiredBounds: Bounds | null;
  timer: number;
};

declare global {
  interface Window {
    getScreenDetails?: () => Promise<Details>;
    ocelliDisplayHandoff?: {
      take(child: Window, screen: string, bounds: Bounds): Promise<Source | null | false>;
    };
  }
}

const LAYOUT_KEY = "ocelli.display-layout.v1";
const CHILD_HASH = "#display-window";
const MAX_LAYOUT_CHARS = 64 * 1024;
const MIN_WINDOW = 120;

function screenKey(screen: ManagedScreen): string {
  return JSON.stringify([
    screen.label, screen.isPrimary, screen.left, screen.top, screen.width, screen.height,
    screen.availLeft, screen.availTop, screen.availWidth, screen.availHeight, screen.devicePixelRatio,
  ]);
}

function label(screen: ManagedScreen): string {
  return (screen.label || "Display") + " · " + screen.width + " × " + screen.height +
    " at (" + screen.left + ", " + screen.top + ")" + (screen.isPrimary ? " · Primary" : "");
}

function windowBounds(child: Window): Bounds {
  return { left: child.screenX, top: child.screenY, width: child.innerWidth, height: child.innerHeight };
}

function viewerBounds(child: Window): Bounds | null {
  try {
    if (!child.closed && child.location.origin === window.location.origin && child.location.pathname === "/") {
      return windowBounds(child);
    }
  } catch {
    // A cross-origin navigation also ends the window's Images ownership.
  }
  return null;
}

function sameBounds(left: Bounds, right: Bounds): boolean {
  return left.left === right.left && left.top === right.top &&
    left.width === right.width && left.height === right.height;
}

function bounded(screen: ManagedScreen, bounds: Bounds): boolean {
  return [bounds.left, bounds.top, bounds.width, bounds.height].every(Number.isSafeInteger) &&
    bounds.width >= MIN_WINDOW && bounds.height >= MIN_WINDOW &&
    bounds.left >= screen.availLeft && bounds.top >= screen.availTop &&
    bounds.left + bounds.width <= screen.availLeft + screen.availWidth &&
    bounds.top + bounds.height <= screen.availTop + screen.availHeight;
}

function defaultBounds(screen: ManagedScreen): Bounds {
  const width = Math.min(880, screen.availWidth);
  const height = Math.min(650, screen.availHeight);
  return {
    left: screen.availLeft + Math.floor((screen.availWidth - width) / 2),
    top: screen.availTop + Math.floor((screen.availHeight - height) / 2),
    width, height,
  };
}

function readLayout(): Layout | null | false {
  try {
    const json = window.localStorage.getItem(LAYOUT_KEY);
    if (json === null) return null;
    if (json.length > MAX_LAYOUT_CHARS) return false;
    const saved = JSON.parse(json) as Partial<Layout> | null;
    if (saved?.version !== 1 || !Array.isArray(saved.screens) || !Array.isArray(saved.windows) ||
        !saved.screens.every((key) => typeof key === "string") ||
        !saved.windows.every((entry) => entry && typeof entry.screen === "string" &&
          [entry.left, entry.top, entry.width, entry.height].every(Number.isSafeInteger)) ||
        new Set(saved.windows.map((entry) => entry.screen)).size !== saved.windows.length) return false;
    return { version: 1, screens: saved.screens, windows: saved.windows };
  } catch {
    return false;
  }
}

export function manageDisplays(
  panel: HTMLElement,
  readSource: () => { source: Source | null; current: () => boolean; connect?: (current: () => boolean) => Promise<DisplaySessionTicket | false> } | string,
): void {
  const select = panel.querySelector<HTMLSelectElement>("#display-choice");
  const detect = panel.querySelector<HTMLButtonElement>("#display-detect");
  const open = panel.querySelector<HTMLButtonElement>("#display-open");
  const save = panel.querySelector<HTMLButtonElement>("#display-save");
  const restore = panel.querySelector<HTMLButtonElement>("#display-restore");
  const status = panel.querySelector<HTMLElement>("#display-status");
  if (!select || !detect || !open || !save || !restore || !status) return;

  let details: Details | undefined;
  let permission: PermissionStatus | undefined;
  let screens = new Map<string, ManagedScreen>();
  let saved = readLayout();
  const watching = new Set<ManagedScreen>();
  const pending = new Map<Window, Pending>();
  const windows = new Map<string, Window>();
  const note = (text: string) => { status.textContent = text; };

  function matchesTopology(layout: Layout): boolean {
    const keys = [...screens.keys()];
    return layout.screens.length === keys.length && layout.screens.every((key, index) => key === keys[index]);
  }

  function savedBounds(key: string): Placement | undefined {
    if (!saved || !matchesTopology(saved)) return undefined;
    const screen = screens.get(key);
    const placement = saved.windows.find((entry) => entry.screen === key);
    return screen && placement && bounded(screen, placement) ? placement : undefined;
  }

  function syncButtons(): void {
    select!.disabled = screens.size === 0;
    open!.disabled = !screens.has(select!.value);
    save!.disabled = windows.size === 0 || screens.size === 0;
    restore!.disabled = !savedBounds(select!.value);
  }

  function updateScreens(): void {
    const previous = select!.value;
    for (const screen of watching) screen.removeEventListener("change", topologyChanged);
    watching.clear();
    const live = (details?.screens ?? []).map((screen) => [screenKey(screen), screen] as const);
    live.sort(([left], [right]) => left < right ? -1 : left === right ? 0 : 1);
    screens = new Map(live);
    if (screens.size !== live.length) screens.clear();
    for (const [key, child] of windows) {
      if (child.closed || !screens.has(key)) windows.delete(key);
    }
    const options = [...screens].map(([key, screen]) => new Option(label(screen), key));
    select!.replaceChildren(...options);
    if (screens.has(previous)) select!.value = previous;
    for (const screen of screens.values()) {
      watching.add(screen);
      screen.addEventListener("change", topologyChanged);
    }
    syncButtons();
  }

  function topologyChanged(): void {
    updateScreens();
    note("Display layout changed. Choose a connected display to open a window.");
  }

  function clearPermission(): void {
    details?.removeEventListener("screenschange", topologyChanged);
    details = undefined;
    updateScreens();
    note("Display permission was denied. Allow it in your browser and try again.");
  }

  function permissionChanged(): void {
    if (permission?.state !== "granted") clearPermission();
  }

  detect.addEventListener("click", async () => {
    if (!window.getScreenDetails) {
      note("Display placement is unavailable in this browser.");
      return;
    }
    detect.disabled = true;
    try {
      const next = await window.getScreenDetails();
      details?.removeEventListener("screenschange", topologyChanged);
      details = next;
      details.addEventListener("screenschange", topologyChanged);
      updateScreens();
      const count = screens.size;
      const extra = saved === false ? " The saved display layout could not be read." :
        saved && !matchesTopology(saved) ? " The saved layout is for a different display setup." : "";
      note(count === 0 ? "No distinct displays could be identified." :
        count + (count === 1 ? " display detected." : " displays detected.") + extra);
      try {
        const query = await navigator.permissions.query({ name: "window-management" as PermissionName });
        permission?.removeEventListener("change", permissionChanged);
        permission = query;
        permission.addEventListener("change", permissionChanged);
        if (permission.state !== "granted") permissionChanged();
      } catch {
        // ScreenDetails still supplies enumeration where permission queries are unavailable.
      }
    } catch {
      clearPermission();
    } finally {
      detect.disabled = false;
    }
  });

  let handoffEpoch = 0;
  window.ocelliDisplayHandoff = {
    async take(child, key, actual) {
      const launch = pending.get(child);
      if (!launch) return false;
      pending.delete(child);
      window.clearTimeout(launch.timer);
      const screen = screens.get(key);
      if (key !== launch.screen || !screen || !details?.screens.some((entry) => screenKey(entry) === key)) {
        note("The browser could not place the viewer window on the selected display.");
        return false;
      }
      const required = launch.requiredBounds;
      if (required && !sameBounds(actual, required)) {
        note("The browser did not restore the saved window position and size.");
        return false;
      }
      if (!launch.current()) {
        note("The source changed before the viewer window opened. Open it again.");
        return false;
      }
      windows.set(key, child);
      const epoch = handoffEpoch;
      const current = () => {
        const now = viewerBounds(child);
        return handoffEpoch === epoch && launch.current() && windows.get(key) === child &&
          now !== null && bounded(screen, now) && (!required || sameBounds(now, required)) &&
          details?.screens.some((entry) => screenKey(entry) === key) === true;
      };
      const session = await launch.connect?.(current);
      if (session === false || !current()) {
        if (windows.get(key) === child) windows.delete(key);
        syncButtons();
        note("The linked stack changed or could not start. Open the viewer window again.");
        return false;
      }
      syncButtons();
      note("Viewer window placed on " + label(screen) + ".");
      return session && launch.source ? { ...launch.source, session } : launch.source;
    },
  };

  function place(restoreSaved: boolean): void {
    updateScreens();
    const key = select!.value;
    const screen = screens.get(key);
    if (!screen) return;
    const bounds = restoreSaved ? savedBounds(key) : defaultBounds(screen);
    if (!bounds || !bounded(screen, bounds)) {
      note("This placement is unavailable on the connected displays.");
      return;
    }
    const existing = windows.get(key);
    const actual = existing && viewerBounds(existing);
    if (existing && actual && bounded(screen, actual)) {
      if (restoreSaved && !sameBounds(actual, bounds)) {
        note("Close the open viewer window before restoring its saved position and size.");
        return;
      }
      existing.focus();
      note("A viewer window is already open on " + label(screen) + ".");
      return;
    }
    windows.delete(key);
    if ([...pending.values()].some((launch) => launch.screen === key)) return;
    const source = readSource();
    if (typeof source === "string") {
      note(source);
      return;
    }
    const child = window.open("/" + CHILD_HASH, "_blank", [
      "popup", "left=" + bounds.left, "top=" + bounds.top,
      "width=" + bounds.width, "height=" + bounds.height,
    ].join(","));
    if (!child) {
      note("The browser blocked the viewer window. Allow popups and try again.");
      return;
    }
    const timer = window.setTimeout(() => {
      if (!pending.delete(child)) return;
      note("The browser did not confirm placement of the viewer window.");
    }, 8000);
    pending.set(child, { ...source, screen: key, requiredBounds: restoreSaved ? bounds : null, timer });
    note("Opening viewer window.");
  }

  open.addEventListener("click", () => place(false));
  restore.addEventListener("click", () => place(true));
  select.addEventListener("change", syncButtons);
  save.addEventListener("click", () => {
    updateScreens();
    const placements: Placement[] = [];
    for (const [key, child] of windows) {
      const screen = screens.get(key);
      if (!screen) continue;
      // A manual move within the selected work area updates its saved position.
      const bounds = viewerBounds(child);
      if (bounds && bounded(screen, bounds)) placements.push({ screen: key, ...bounds });
    }
    if (!placements.length) {
      note("No viewer windows are in their selected display work areas.");
      return;
    }
    const layout: Layout = { version: 1, screens: [...screens.keys()], windows: placements };
    try {
      const json = JSON.stringify(layout);
      if (json.length > MAX_LAYOUT_CHARS) throw new Error("display layout exceeds storage limit");
      window.localStorage.setItem(LAYOUT_KEY, json);
      saved = layout;
      syncButtons();
      note("Display layout saved.");
    } catch {
      note("This browser could not save the display layout.");
    }
  });
  window.addEventListener("pagehide", () => {
    handoffEpoch += 1;
    for (const launch of pending.values()) window.clearTimeout(launch.timer);
    pending.clear();
  });
  syncButtons();
  detect.disabled = false;
}

export async function takeDisplaySource(): Promise<Source | null | false> {
  if (window.location.hash !== CHILD_HASH) return false;
  window.history.replaceState(null, "", window.location.pathname);
  try {
    const details = await window.getScreenDetails?.();
    if (!details) return false;
    const handoff = (window.opener as Window | null)?.ocelliDisplayHandoff;
    return handoff ? await handoff.take(window, screenKey(details.currentScreen), windowBounds(window)) : false;
  } catch {
    return false;
  } finally {
    window.opener = null;
  }
}
