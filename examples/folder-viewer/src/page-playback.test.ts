/** F-332 actual page timing controls in a CPU sandbox. No browser proof. */
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { describe, expect, it, vi } from "vitest";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const script = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", script, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration).map(node => [node.name!.text, node.getText(parsed)]));

function page(names: string[], globals: Record<string, unknown> = {}) {
  const context = createContext({ mixedScene: null, Error, Number, Boolean, String, Map, Set, ...globals });
  for (const name of names) {
    const text = functions.get(name);
    if (!text) throw new Error("missing actual page function " + name);
    runInContext(text, context);
  }
  return {
    context,
    call<T>(name: string, ...args: unknown[]): T {
      const fn = runInContext(name, context) as (...values: unknown[]) => T;
      return fn(...args);
    }
  };
}

function button() {
  const node = {
    disabled: false,
    active: false,
    pressed: null as string | null,
    classList: { toggle(name: string, on: boolean) { if (name === "active") node.active = on; } },
    setAttribute(name: string, value: string) { if (name === "aria-pressed") node.pressed = value; }
  };
  return node;
}

const folderVideoInterval = (source: unknown, from: number, to: number, wrapped: boolean) => {
  void source;
  void wrapped;
  return Math.abs(to - from) * 5;
};

const frameImage = (frame: number, cine = "frame-time", frameTimeMs = "40") => ({
  file: "frame-time.dcm", frame, info: { cine, frameTimeMs }
});

describe("F-332 markup", () => {
  it("puts File timing and Custom FPS in the Playback ribbon and removes Use the slider", () => {
    const playback = html.slice(html.indexOf('id="ribbon-panel-playback"'), html.indexOf('id="ribbon-panel-image"'));
    expect(playback).toContain('id="timing-file"');
    expect(playback).toContain('id="timing-custom"');
    expect(playback).toContain('id="fps"');
    const scrubber = html.slice(html.indexOf('<div class="scrubber">'), html.indexOf('<p id="sentence">'));
    expect(scrubber).not.toContain('id="use-slider"');
    expect(scrubber).toContain('id="cine-line"');
    expect(scrubber).toContain('id="scrub"');
    expect(scrubber).toContain('id="counter"');
  });
});

describe("F-332 timing state", () => {
  function timing(globals: Record<string, unknown> = {}) {
    return page(["timingState", "fileTimingOffered", "cineText", "videoImage", "videoInterval", "sameFileNext"], {
      timingMode: "file", folderVideoModule: { folderVideoInterval }, playing: false, playLate: false, ...globals
    });
  }

  it("offers File timing for a same-file Frame Time and names the rate", () => {
    const p = timing();
    const state = p.call<{ offered: boolean; text: string }>("timingState", frameImage(0), frameImage(1));
    expect(state.offered).toBe(true);
    expect(state.text).toContain("Frame Time 40 ms");
  });

  it("refuses File timing for a cross-file step and names the slider", () => {
    const p = timing();
    const a = frameImage(0);
    const b = { ...frameImage(1), file: "other.dcm" };
    const state = p.call<{ offered: boolean; text: string }>("timingState", a, b);
    expect(state.offered).toBe(false);
    expect(state.text).toContain("slider");
  });

  it("refuses File timing for a vector, rate-only, unusable or unreadable source", () => {
    for (const cine of ["vector", "rate", "unusable", "unreadable", "none"]) {
      const p = timing();
      const state = p.call<{ offered: boolean; text: string }>("timingState", frameImage(0, cine), frameImage(1, cine));
      expect(state.offered).toBe(false);
      expect(state.text).toContain("slider");
    }
  });

  it("offers File timing for a same-stream video interval", () => {
    const p = timing();
    const image = { file: "video.dcm", frame: 0, video: { source: {} }, info: { cine: "none" } };
    const next = { ...image, frame: 1 };
    const state = p.call<{ offered: boolean; text: string }>("timingState", image, next);
    expect(state.offered).toBe(true);
    expect(state.text).toContain("Video stream interval 5 ms");
  });

  it("treats a non-finite Frame Time as no file timing in both the offer and the sentence", () => {
    const p = timing();
    const a = frameImage(0, "frame-time", "1e999");
    const b = frameImage(1, "frame-time", "1e999");
    const state = p.call<{ offered: boolean; text: string }>("timingState", a, b);
    expect(state.offered).toBe(false);
    expect(state.text).toContain("no Frame Time");
  });

  it("names the reason on an empty local viewport", () => {
    const p = timing();
    const state = p.call<{ offered: boolean; text: string }>("timingState", null, null);
    expect(state.offered).toBe(false);
    expect(state.text).toBe("This cell shows no image. The rate is the slider.");
  });

  it("names the reason while an image is still loading", () => {
    const p = timing();
    const state = p.call<{ offered: boolean; text: string }>("timingState",
      { file: "loading.dcm", frame: 0, info: null }, { file: "loading.dcm", frame: 1, info: null });
    expect(state.offered).toBe(false);
    expect(state.text).toBe("This image gives no timing. The rate is the slider.");
  });
});

describe("F-332 control state", () => {
  function controls(timingMode: string) {
    const file = button(), custom = button(), fps = { disabled: false };
    const p = page(["syncTimingControls"], { timingMode, timingFileButton: file, timingCustomButton: custom, fpsInput: fps });
    return { p, file, custom, fps };
  }

  it("activates File timing and disables FPS when File is offered and preferred", () => {
    const c = controls("file");
    c.p.call("syncTimingControls", { offered: true, text: "Frame Time 40 ms" });
    expect(c.file.disabled).toBe(false);
    expect(c.file.active).toBe(true);
    expect(c.file.pressed).toBe("true");
    expect(c.custom.active).toBe(false);
    expect(c.custom.pressed).toBe("false");
    expect(c.fps.disabled).toBe(true);
  });

  it("keeps File timing visible and disabled when it is not offered, and activates Custom FPS", () => {
    const c = controls("file");
    c.p.call("syncTimingControls", { offered: false, text: "The rate is the slider." });
    expect(c.file.disabled).toBe(true);
    expect(c.file.active).toBe(false);
    expect(c.file.pressed).toBe("false");
    expect(c.custom.active).toBe(true);
    expect(c.custom.pressed).toBe("true");
    expect(c.fps.disabled).toBe(false);
  });

  it("activates Custom FPS and enables FPS when the user explicitly selects it", () => {
    const c = controls("custom");
    c.p.call("syncTimingControls", { offered: true, text: "Frame Time 40 ms. The rate is the slider." });
    expect(c.file.active).toBe(false);
    expect(c.custom.active).toBe(true);
    expect(c.fps.disabled).toBe(false);
  });

  it("writes the empty-viewport reason and keeps Custom FPS effective", () => {
    const file = button(), custom = button(), fps = { disabled: false };
    const line = { textContent: "", title: "" };
    const p = page(["syncCineLine", "timingRefusalText", "timingState", "fileTimingOffered", "cineText",
      "videoImage", "videoInterval", "sameFileNext", "syncTimingControls"], {
      activeViewport: () => ({}), displayedImage: () => null, seriesByKey: new Map(), upcomingImage: () => null,
      cineShown: "", cineLine: line, timingMode: "custom", timingFileButton: file,
      timingCustomButton: custom, fpsInput: fps, remoteOwns: () => false,
      folderVideoModule: { folderVideoInterval }, playing: false, playLate: false,
    });
    p.call("syncCineLine");
    expect(line.textContent).toBe("This cell shows no image. The rate is the slider.");
    expect(file.disabled).toBe(true);
    expect(file.active).toBe(false);
    expect(file.pressed).toBe("false");
    expect(custom.active).toBe(true);
    expect(custom.pressed).toBe("true");
    expect(fps.disabled).toBe(false);
  });

  it("writes the loading-image reason and keeps Custom FPS effective", () => {
    const image = { file: "loading.dcm", frame: 0, info: null };
    const file = button(), custom = button(), fps = { disabled: false };
    const line = { textContent: "", title: "" };
    const p = page(["syncCineLine", "timingRefusalText", "timingState", "fileTimingOffered", "cineText",
      "videoImage", "videoInterval", "sameFileNext", "syncTimingControls"], {
      activeViewport: () => ({}), displayedImage: () => image, seriesByKey: new Map(), upcomingImage: () => null,
      cineShown: "", cineLine: line, timingMode: "custom", timingFileButton: file,
      timingCustomButton: custom, fpsInput: fps, remoteOwns: () => false,
      folderVideoModule: { folderVideoInterval }, playing: false, playLate: false,
    });
    p.call("syncCineLine");
    expect(line.textContent).toBe("This image gives no timing. The rate is the slider.");
    expect(file.disabled).toBe(true);
    expect(file.active).toBe(false);
    expect(file.pressed).toBe("false");
    expect(custom.active).toBe(true);
    expect(custom.pressed).toBe("true");
    expect(fps.disabled).toBe(false);
  });
});

describe("F-332 foreign-frame refusal", () => {
  function refusal(vp: unknown, remote = false) {
    const status = { textContent: "" };
    const remoteState = vi.fn();
    const p = page(["timingRefusalText", "timingRefused"], {
      remoteOwns: () => remote, activeViewport: () => vp, status, remoteState, timingMode: "file"
    });
    return { p, status, remoteState };
  }

  it("names a waveform and leaves the preferred mode unchanged", () => {
    const c = refusal({ signalDisplayed: true });
    expect(c.p.call("timingRefusalText", { signalDisplayed: true })).toBe("Not available on a waveform.");
    expect(c.p.call("timingRefused")).toBe(true);
    expect(c.status.textContent).toBe("Not available on a waveform.");
    expect(c.remoteState).not.toHaveBeenCalled();
    expect(c.p.context.timingMode).toBe("file");
  });

  it("names a remote frame and leaves the preferred mode unchanged", () => {
    const c = refusal({ signalDisplayed: false }, true);
    expect(c.p.call("timingRefused")).toBe(true);
    expect(c.remoteState).toHaveBeenCalledWith("Cine play is not available on the remote frame.");
    expect(c.status.textContent).toBe("");
    expect(c.p.context.timingMode).toBe("file");
  });

  it("allows a local image with no refusal", () => {
    const c = refusal({ signalDisplayed: false });
    expect(c.p.call("timingRefused")).toBe(false);
    expect(c.status.textContent).toBe("");
    expect(c.remoteState).not.toHaveBeenCalled();
  });
});

describe("F-332 keyboard ownership", () => {
  it("gives the rate slider its own arrow keys and leaves the scrubber to image navigation", () => {
    const p = page(["typingTarget"]);
    const range = { tagName: "INPUT", type: "range" };
    expect(p.call("typingTarget", { target: { ...range, id: "fps" } })).toBe(true);
    expect(p.call("typingTarget", { target: { ...range, id: "scrub" } })).toBe(false);
  });
});

describe("F-332 interval selection", () => {
  function intervals(globals: Record<string, unknown> = {}) {
    return page(["videoImage", "videoInterval", "sameFileNext", "fileInterval", "stepInterval"], {
      timingMode: "file", fpsInput: { value: "10" }, folderVideoModule: { folderVideoInterval }, ...globals
    });
  }

  it("uses Frame Time on a same-file step in File timing", () => {
    const p = intervals();
    expect(p.call("fileInterval", frameImage(0), frameImage(1))).toBe(40);
    expect(p.call("stepInterval", frameImage(0), frameImage(1))).toBe(40);
  });

  it("returns no file interval in Custom FPS and uses the saved rate", () => {
    const p = intervals({ timingMode: "custom" });
    expect(p.call("fileInterval", frameImage(0), frameImage(1))).toBeNull();
    expect(p.call("stepInterval", frameImage(0), frameImage(1))).toBe(100);
  });

  it("uses the saved rate on a cross-file step without writing the preference or changing the mode", () => {
    let writes = 0;
    const p = intervals({ savePreference: () => { writes += 1; } });
    const a = frameImage(0);
    const b = { ...frameImage(1), file: "other.dcm" };
    expect(p.call("fileInterval", a, b)).toBeNull();
    expect(p.call("stepInterval", a, b)).toBe(100);
    expect(writes).toBe(0);
    expect(p.context.timingMode).toBe("file");
  });

  it("uses the saved rate on an invalid-timing step and keeps File preferred", () => {
    const p = intervals();
    const a = { ...frameImage(0), info: { cine: "vector" } };
    const b = { ...frameImage(1), info: { cine: "vector" } };
    expect(p.call("fileInterval", a, b)).toBeNull();
    expect(p.call("stepInterval", a, b)).toBe(100);
    expect(p.context.timingMode).toBe("file");
  });

  it("uses a same-stream video interval and refuses a cross-stream step", () => {
    const p = intervals();
    const a = { file: "video.dcm", frame: 0, video: { source: {} }, info: { cine: "none" } };
    const b = { ...a, frame: 1 };
    expect(p.call("fileInterval", a, b)).toBe(5);
    expect(p.call("stepInterval", a, b)).toBe(5);
    const c = { ...a, file: "other-video.dcm" };
    expect(p.call("fileInterval", a, c)).toBeNull();
    expect(p.call("stepInterval", a, c)).toBe(100);
  });
});

describe("F-332 timing button keys", () => {
  function keys(target: unknown, file: unknown = {}, custom: unknown = {}, key = " ") {
    const preventDefault = vi.fn();
    const togglePlay = vi.fn();
    const showIndex = vi.fn();
    const p = page(["onKey", "viewerPickerTarget", "timingButtonTarget"], {
      timingFileButton: file, timingCustomButton: custom, modal: { hidden: true }, draft: null,
      noteInput: { hidden: true }, typingTarget: () => false, MAC_PLATFORM: false,
      activeViewport: () => ({ viewIndex: 0 }), sculpt: false, revealViewerControl: vi.fn(), playButton: {},
      togglePlay, remoteOwns: () => false, remoteLocalAction: () => true,
      volumeBetweenStep: () => false, showIndex,
    });
    const event = { key, target, preventDefault, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false };
    p.call("onKey", event);
    return { preventDefault, togglePlay, showIndex };
  }

  it("keeps Space and Enter native on the timing buttons", () => {
    const file = button(), custom = button();
    for (const [target, key] of [[file, " "], [custom, " "], [file, "Enter"], [custom, "Enter"]] as const) {
      const c = keys(target, file, custom, key);
      expect(c.preventDefault).not.toHaveBeenCalled();
      expect(c.togglePlay).not.toHaveBeenCalled();
      expect(c.showIndex).not.toHaveBeenCalled();
    }
  });

  it("still uses Space for cine outside the timing buttons", () => {
    const c = keys({ tagName: "DIV" });
    expect(c.preventDefault).toHaveBeenCalledTimes(1);
    expect(c.togglePlay).toHaveBeenCalledTimes(1);
    expect(c.showIndex).not.toHaveBeenCalled();
  });

  it("lets a focused timing button use the navigation shortcut", () => {
    const file = button(), custom = button();
    const c = keys(file, file, custom, "ArrowRight");
    expect(c.preventDefault).toHaveBeenCalledTimes(1);
    expect(c.showIndex).toHaveBeenCalledWith({ viewIndex: 0 }, 1);
    expect(c.togglePlay).not.toHaveBeenCalled();
  });
});

describe("F-332 File handler order", () => {
  it("checks the refusal before the disabled File button so a forced click writes it", () => {
    const start = html.indexOf('timingFileButton.addEventListener("click", () => {');
    expect(start).toBeGreaterThan(-1);
    const bodyStart = html.indexOf("{", start) + 1;
    const bodyEnd = html.indexOf("\n});", bodyStart);
    expect(bodyEnd).toBeGreaterThan(bodyStart);
    const body = html.slice(bodyStart, bodyEnd);
    const refused = vi.fn(() => true);
    const sync = vi.fn();
    const context = createContext({
      timingRefused: refused, timingFileButton: { disabled: true },
      timingMode: "custom", syncCineLine: sync,
    });
    runInContext(`function fileClick() {${body}}`, context);
    runInContext("fileClick()", context);
    expect(refused).toHaveBeenCalledTimes(1);
    expect(sync).not.toHaveBeenCalled();
    expect(context.timingMode).toBe("custom");
  });
});
