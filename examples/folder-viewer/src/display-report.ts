import type { Details, ManagedScreen } from "./display-window.js";

function dimension(value: number): string {
  return Number.isSafeInteger(value) && value > 0 ? String(value) : "Unavailable";
}

export function manageDisplayReport(panel: HTMLElement): void {
  const detect = panel.querySelector<HTMLButtonElement>("#display-report-probe")!;
  const status = panel.querySelector<HTMLElement>("#display-report-status")!;
  const facts = panel.querySelector<HTMLElement>("#display-report-facts")!;
  const fields = Array.from(facts.querySelectorAll<HTMLElement>("dd"));
  let details: Details | undefined;
  let screen: ManagedScreen | undefined;
  let permission: PermissionStatus | undefined;
  let generation = 0;

  function clear(message: string): void {
    generation += 1;
    details?.removeEventListener("currentscreenchange", update);
    details?.removeEventListener("screenschange", update);
    screen?.removeEventListener("change", update);
    permission?.removeEventListener("change", permissionChanged);
    details = undefined;
    screen = undefined;
    permission = undefined;
    facts.hidden = true;
    for (const field of fields) field.textContent = "";
    status.textContent = message;
    detect.disabled = false;
  }

  function update(): void {
    if (!details) return;
    const current = details.currentScreen;
    if (screen !== current) {
      screen?.removeEventListener("change", update);
      screen = current;
      screen.addEventListener("change", update);
    }
    const ratio = current.devicePixelRatio;
    const values = [
      current.label || "Unavailable",
      Number.isSafeInteger(current.width) && current.width > 0 &&
        Number.isSafeInteger(current.height) && current.height > 0
        ? current.width + " × " + current.height : "Unavailable",
      Number.isFinite(ratio) && ratio > 0 ? String(ratio) : "Unavailable",
      dimension(current.colorDepth),
      details.screens.length > 1 ? "Yes" : "No",
    ];
    fields.forEach((field, index) => { field.textContent = values[index] ?? null; });
    facts.hidden = false;
    status.textContent = "";
  }

  function permissionChanged(): void {
    if (permission?.state !== "granted") clear("Display permission was denied or revoked. Select Detect current display to retry.");
  }

  detect.addEventListener("click", async () => {
    clear("Detecting current display…");
    if (!window.getScreenDetails) {
      clear("Display capabilities are unavailable in this browser.");
      return;
    }
    const request = generation;
    detect.disabled = true;
    try {
      const discovery = window.getScreenDetails();
      const watching = navigator.permissions?.query({ name: "window-management" as PermissionName }).then((query) => {
        if (generation !== request) return;
        permission = query;
        permission.addEventListener("change", permissionChanged);
        if (permission.state === "denied") permissionChanged();
        return permission;
      }).catch(() => undefined);
      const next = await discovery;
      const observedPermission = await watching;
      if (generation !== request) return;
      if (!observedPermission) {
        clear("Display permission status is unavailable. Select Detect current display to retry.");
        return;
      }
      if (observedPermission.state !== "granted") {
        permissionChanged();
        return;
      }
      details = next;
      details.addEventListener("currentscreenchange", update);
      details.addEventListener("screenschange", update);
      update();
      detect.disabled = false;
    } catch {
      if (generation === request) clear("Display permission was denied or revoked. Select Detect current display to retry.");
    }
  });

  window.addEventListener("pagehide", () => clear(""));
}
