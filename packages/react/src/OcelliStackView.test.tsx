// @vitest-environment jsdom
/**
 * F-305 AC7 and AC8 are at the end: the overlay slot above the canvas host,
 * fed from `onView`, and pointer pass-through.
 *
 * F-301 AC23. `useStackView` makes one view per mount and destroys it on
 * unmount. `OcelliStackView` calls `setStack` only when `entries` changes
 * by value, `show` when `index` changes, and `setDisplay` when `display`
 * changes by value. `createStackView` is replaced by a recorder, so the
 * test counts calls and draws nothing.
 */
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type {
  StackDecodePool,
  StackDisplay,
  StackEntry,
  StackPixelMap,
  StackView,
  StackViewOptions,
  StackWindow,
} from "@ocelli/core";

interface Recorded {
  readonly calls: string[];
  readonly host: HTMLElement;
  readonly petInterpolation: StackViewOptions["petInterpolation"];
  /** Present `map` as the render worker's readback would, F-305. */
  readonly present: (map: StackPixelMap | null) => void;
  readonly listeners: () => number;
}

const made: Recorded[] = [];

vi.mock("@ocelli/core", () => ({
  createStackView(host: HTMLElement, options: StackViewOptions): StackView {
    let map: StackPixelMap | null = null;
    const listeners = new Set<(next: StackPixelMap | null) => void>();
    // The real view appends its canvas into the host, so a pointer event
    // can start on it.
    host.appendChild(host.ownerDocument.createElement("canvas"));
    const record: Recorded = {
      calls: [],
      host,
      petInterpolation: options.petInterpolation,
      present(next) {
        map = next;
        for (const listener of [...listeners]) listener(next);
      },
      listeners: () => listeners.size,
    };
    made.push(record);
    let length = 0;
    const view = {
      host,
      pixelMap: () => map,
      onView(listener: (next: StackPixelMap | null) => void) {
        listeners.add(listener);
        return () => {
          listeners.delete(listener);
        };
      },
      get length() {
        return length;
      },
      setStack(entries: readonly StackEntry[]) {
        length = entries.length;
        record.calls.push(`setStack ${entries.length}`);
      },
      show(index: number) {
        record.calls.push(`show ${index}`);
        return Promise.resolve({ status: "superseded", index });
      },
      setDisplay(display: StackDisplay) {
        record.calls.push(`setDisplay ${display.zoom}`);
      },
      destroy() {
        record.calls.push("destroy");
      },
    };
    return view as unknown as StackView;
  },
}));

const { OcelliStackView } = await import("./OcelliStackView.js");

afterEach(() => {
  cleanup();
  made.length = 0;
});

const pool = {} as StackDecodePool;
const entries = (): StackEntry[] => [
  { url: "http://ocelli.test/0.dcm", frame: 0 },
  { url: "http://ocelli.test/1.dcm", frame: 0 },
];
const display = (zoom = 1): StackDisplay => ({ window: null, invert: false, zoom, pan: { x: 0, y: 0 } });

describe("F-301 AC23, OcelliStackView", () => {
  it("F-328 forwards the PET option and replaces only the view whose option changed", async () => {
    const props = { pool, entries: entries(), index: 0, display: display() };
    const enabled = render(<OcelliStackView {...props} petInterpolation="linear" />);
    render(<OcelliStackView {...props} />);
    await act(async () => undefined);
    expect(made.map((record) => record.petInterpolation)).toEqual(["linear", undefined]);
    enabled.rerender(<OcelliStackView {...props} />);
    await act(async () => undefined);
    expect(made.map((record) => record.petInterpolation)).toEqual(["linear", undefined, undefined]);
    expect(made[0]?.calls).toContain("destroy");
    expect(made[1]?.calls).not.toContain("destroy");
  });

  it("makes one view, and calls only on a change by value", async () => {
    const view = render(<OcelliStackView pool={pool} entries={entries()} index={0} display={display()} />);
    await act(async () => undefined);
    expect(made).toHaveLength(1);
    const calls = made[0]?.calls ?? [];
    expect(calls).toEqual(["setDisplay 1", "setStack 2", "show 0"]);

    view.rerender(<OcelliStackView pool={pool} entries={entries()} index={0} display={display()} />);
    await act(async () => undefined);
    expect(made).toHaveLength(1);
    expect(calls).toHaveLength(3);

    view.rerender(<OcelliStackView pool={pool} entries={entries()} index={1} display={display()} />);
    await act(async () => undefined);
    expect(calls.slice(3)).toEqual(["show 1"]);

    view.rerender(<OcelliStackView pool={pool} entries={entries()} index={1} display={display(2)} />);
    await act(async () => undefined);
    expect(calls.slice(4)).toEqual(["setDisplay 2"]);

    view.rerender(<OcelliStackView pool={pool} entries={entries().slice(0, 1)} index={0} display={display(2)} />);
    await act(async () => undefined);
    expect(calls.slice(5)).toEqual(["setStack 1", "show 0"]);

    view.unmount();
    expect(calls.at(-1)).toBe("destroy");
    expect(made).toHaveLength(1);
  });

  it("keeps the stack and display when record fields are reordered", async () => {
    const initial = { ...display(), window: { center: 20, width: 40 } };
    const view = render(<OcelliStackView pool={pool} entries={entries()} index={0} display={initial} />);
    await act(async () => undefined);
    const calls = made[0]?.calls ?? [];
    expect(calls).toEqual(["setDisplay 1", "setStack 2", "show 0"]);

    const reorderedEntries = entries().map(({ url, frame }) => ({ frame, url }));
    const reorderedDisplay = { pan: { y: 0, x: 0 }, zoom: 1, invert: false, window: { width: 40, center: 20 } };
    view.rerender(<OcelliStackView pool={pool} entries={reorderedEntries} index={0} display={reorderedDisplay} />);
    await act(async () => undefined);
    expect(calls).toEqual(["setDisplay 1", "setStack 2", "show 0"]);

    view.rerender(<OcelliStackView pool={pool} entries={reorderedEntries.reverse()} index={0} display={reorderedDisplay} />);
    await act(async () => undefined);
    expect(calls.slice(3)).toEqual(["setStack 2", "show 0"]);
  });

  it("applies changes to valid options provided by prototype getters", async () => {
    class Entry implements StackEntry {
      get url() { return "http://ocelli.test/0.dcm"; }
      get frame() { return 0; }
    }
    class NextEntry extends Entry {
      override get url() { return "http://ocelli.test/1.dcm"; }
    }
    const view = render(<OcelliStackView pool={pool} entries={[new Entry()]} index={0} display={display()} />);
    await act(async () => undefined);
    view.rerender(<OcelliStackView pool={pool} entries={[new NextEntry()]} index={0} display={display()} />);
    await act(async () => undefined);
    expect(made[0]?.calls).toEqual(["setDisplay 1", "setStack 1", "show 0", "setStack 1", "show 0"]);
  });

  it("forwards a new unknown own field to the core setter", async () => {
    const view = render(<OcelliStackView pool={pool} entries={entries()} index={0} display={display()} />);
    await act(async () => undefined);
    const withExtra = Object.defineProperty(display(), "typo", { value: undefined });
    view.rerender(<OcelliStackView pool={pool} entries={entries()} index={0} display={withExtra} />);
    await act(async () => undefined);
    expect(made[0]?.calls).toEqual(["setDisplay 1", "setStack 2", "show 0", "setDisplay 1"]);
  });

  it("hands the view to viewRef and null on unmount", async () => {
    const seen: (StackView | null)[] = [];
    const view = render(
      <OcelliStackView pool={pool} entries={entries()} index={0} display={display()} viewRef={(v) => seen.push(v)} />,
    );
    await act(async () => undefined);
    expect(seen).toHaveLength(1);
    expect(seen[0]?.host).toBe(made[0]?.host);
    view.unmount();
    expect(seen.at(-1)).toBeNull();
  });
});

const MAP: StackPixelMap = Object.freeze({
  rows: 2,
  columns: 4,
  affine: Object.freeze({ a: 50, b: 0, c: 0, d: 50, e: 0, f: 0 }),
  scale: 50,
  generation: 1,
});

describe("F-305 AC7, the overlay slot", () => {
  it("renders after and above the canvas host, null first, then each presented map, then null after clear", async () => {
    const seen: (StackPixelMap | null)[] = [];
    const overlay = (map: StackPixelMap | null) => {
      seen.push(map);
      return <svg data-testid="mask" data-columns={map?.columns ?? "none"} />;
    };
    const view = render(
      <OcelliStackView pool={pool} entries={entries()} index={0} display={display()} className="box" overlay={overlay} />,
    );
    await act(async () => undefined);
    const host = made[0]?.host as HTMLElement;
    const box = host.parentElement as HTMLElement;
    const outer = box.parentElement as HTMLElement;
    expect(outer.className).toBe("box");
    // The caller's class positions the outer element, so it carries no
    // inline style that would override it.
    expect(outer.getAttribute("style")).toBeNull();
    expect(box.style.position).toBe("relative");
    expect([box.style.width, box.style.height]).toEqual(["100%", "100%"]);
    expect([host.style.width, host.style.height]).toEqual(["100%", "100%"]);
    const layer = outer.querySelector("[data-ocelli-stack-overlay]") as HTMLElement;
    expect(layer).not.toBeNull();
    // After the host in document order, so it paints above the canvas.
    expect(Array.from(box.children)).toEqual([host, layer]);
    expect(layer.style.position).toBe("absolute");
    expect(layer.style.inset).toBe("0px");
    expect(seen.every((map) => map === null)).toBe(true);
    expect(view.getByTestId("mask").getAttribute("data-columns")).toBe("none");

    await act(async () => made[0]?.present(MAP));
    expect(seen.at(-1)).toBe(MAP);
    expect(view.getByTestId("mask").getAttribute("data-columns")).toBe("4");

    await act(async () => made[0]?.present(null));
    expect(seen.at(-1)).toBeNull();
    expect(view.getByTestId("mask").getAttribute("data-columns")).toBe("none");

    view.unmount();
    expect(made[0]?.listeners()).toBe(0);
  });

  it("renders no overlay layer without the prop", async () => {
    render(<OcelliStackView pool={pool} entries={entries()} index={0} display={display()} />);
    await act(async () => undefined);
    const host = made[0]?.host as HTMLElement;
    expect(host.parentElement?.querySelector("[data-ocelli-stack-overlay]")).toBeNull();
  });
});

describe("F-305 AC8, pointer pass-through", () => {
  it("a pointerdown on the canvas reaches the app's wrapper unprevented, and the layer opts children in", async () => {
    const received: { type: string; prevented: boolean }[] = [];
    const clicked: string[] = [];
    const view = render(
      <div
        data-testid="wrapper"
        onPointerDown={(event) => received.push({ type: event.type, prevented: event.defaultPrevented })}
      >
        <OcelliStackView
          pool={pool}
          entries={entries()}
          index={0}
          display={display()}
          overlay={() => (
            <button type="button" data-testid="handle" style={{ pointerEvents: "auto" }} onClick={() => clicked.push("handle")} />
          )}
        />
      </div>,
    );
    await act(async () => undefined);
    const host = made[0]?.host as HTMLElement;
    const canvas = host.querySelector("canvas") as HTMLCanvasElement;
    const event = new PointerEvent("pointerdown", { bubbles: true, cancelable: true });
    canvas.dispatchEvent(event);
    expect(received).toEqual([{ type: "pointerdown", prevented: false }]);
    expect(event.defaultPrevented).toBe(false);
    const layer = host.parentElement?.querySelector("[data-ocelli-stack-overlay]") as HTMLElement;
    expect(layer.style.pointerEvents).toBe("none");
    const handle = view.getByTestId("handle");
    expect(handle.style.pointerEvents).toBe("auto");
    handle.click();
    expect(clicked).toEqual(["handle"]);
  });
});

describe("F-305 review pass 1, S1: a className that positions the view wins", () => {
  it("keeps 'absolute inset-0' on the outer element with no inline position over it", async () => {
    const parent = document.createElement("div");
    parent.className = "relative";
    document.body.append(parent);
    render(
      <OcelliStackView pool={pool} entries={entries()} index={0} display={display()} className="absolute inset-0" overlay={() => null} />,
      { container: parent },
    );
    await act(async () => undefined);
    const outer = parent.firstElementChild as HTMLElement;
    expect(outer.className).toBe("absolute inset-0");
    expect(outer.style.position).toBe("");
    expect(outer.contains(made[0]?.host as HTMLElement)).toBe(true);
    parent.remove();
  });
});

/** F-325. A stack whose entries and display can be mutated where they stand. */
interface MutableEntry {
  url: string;
  frame: number;
}
interface MutableWindow {
  center: number;
  width: number;
  fn?: NonNullable<StackWindow["fn"]>;
}
interface MutableDisplay {
  window: MutableWindow | null;
  invert: boolean;
  zoom: number;
  pan: { x: number; y: number };
}

const mutableEntries = (): MutableEntry[] => [
  { url: "http://ocelli.test/0.dcm", frame: 0 },
  { url: "http://ocelli.test/1.dcm", frame: 0 },
];
const mutableDisplay = (zoom = 1): MutableDisplay => ({
  window: null,
  invert: false,
  zoom,
  pan: { x: 0, y: 0 },
});

describe("F-325, the per-render key", () => {
  it("records the setStack and show calls across same, equal, changed and mutated entries", async () => {
    const held = mutableEntries();
    const view = render(<OcelliStackView pool={pool} entries={held} index={0} display={display()} />);
    await act(async () => undefined);
    const calls = made[0]?.calls ?? [];
    expect(calls).toEqual(["setDisplay 1", "setStack 2", "show 0"]);

    // The same array with a new index: show only.
    view.rerender(<OcelliStackView pool={pool} entries={held} index={1} display={display()} />);
    await act(async () => undefined);
    expect(calls.slice(3)).toEqual(["show 1"]);

    // The same array and index again: nothing.
    view.rerender(<OcelliStackView pool={pool} entries={held} index={1} display={display()} />);
    await act(async () => undefined);
    expect(calls.slice(4)).toEqual([]);

    // A new array with equal contents: nothing.
    view.rerender(<OcelliStackView pool={pool} entries={mutableEntries()} index={1} display={display()} />);
    await act(async () => undefined);
    expect(calls.slice(4)).toEqual([]);

    // The same array mutated in place, order swapped: the stack and the show.
    held.reverse();
    view.rerender(<OcelliStackView pool={pool} entries={held} index={1} display={display()} />);
    await act(async () => undefined);
    expect(calls.slice(4)).toEqual(["setStack 2", "show 1"]);

    // The same array mutated in place, one frame changed: the stack and the show.
    const first = held[0];
    if (first === undefined) throw new Error("the fixture has no first entry");
    first.frame = 3;
    view.rerender(<OcelliStackView pool={pool} entries={held} index={1} display={display()} />);
    await act(async () => undefined);
    expect(calls.slice(6)).toEqual(["setStack 2", "show 1"]);

    // The same array shortened in place: the stack and the show.
    held.pop();
    view.rerender(<OcelliStackView pool={pool} entries={held} index={0} display={display()} />);
    await act(async () => undefined);
    expect(calls.slice(8)).toEqual(["setStack 1", "show 0"]);

    // A new array with changed contents: the stack and the show.
    view.rerender(<OcelliStackView pool={pool} entries={mutableEntries().slice(0, 1)} index={0} display={display()} />);
    await act(async () => undefined);
    expect(calls.slice(10)).toEqual(["setStack 1", "show 0"]);
  });

  it("forwards an entry deleted in place and the hole refilled in place", async () => {
    const held = mutableEntries();
    const view = render(<OcelliStackView pool={pool} entries={held} index={0} display={display()} />);
    await act(async () => undefined);
    const calls = made[0]?.calls ?? [];
    expect(calls).toEqual(["setDisplay 1", "setStack 2", "show 0"]);
    const second = held[1];
    if (second === undefined) throw new Error("the fixture has no second entry");

    // A hole where an entry was: the length is unchanged and the stack is not.
    delete held[1];
    view.rerender(<OcelliStackView pool={pool} entries={held} index={0} display={display()} />);
    await act(async () => undefined);
    const afterDelete = calls.slice(3);
    expect(afterDelete).toContain("setStack 2");

    // The same entry put back in the hole: the stack again.
    held[1] = second;
    view.rerender(<OcelliStackView pool={pool} entries={held} index={0} display={display()} />);
    await act(async () => undefined);
    expect(calls.slice(3 + afterDelete.length)).toContain("setStack 2");
  });

  it("records the setDisplay calls across same, equal and mutated displays", async () => {
    const held = mutableDisplay();
    const view = render(<OcelliStackView pool={pool} entries={entries()} index={0} display={held} />);
    await act(async () => undefined);
    const calls = made[0]?.calls ?? [];
    expect(calls).toEqual(["setDisplay 1", "setStack 2", "show 0"]);

    // The same display with a new index: show only.
    view.rerender(<OcelliStackView pool={pool} entries={entries()} index={1} display={held} />);
    await act(async () => undefined);
    expect(calls.slice(3)).toEqual(["show 1"]);

    // A new display with equal contents: nothing.
    view.rerender(<OcelliStackView pool={pool} entries={entries()} index={1} display={mutableDisplay()} />);
    await act(async () => undefined);
    expect(calls.slice(4)).toEqual([]);

    // The same display mutated in place, zoom changed: setDisplay only.
    held.zoom = 2;
    view.rerender(<OcelliStackView pool={pool} entries={entries()} index={1} display={held} />);
    await act(async () => undefined);
    expect(calls.slice(4)).toEqual(["setDisplay 2"]);

    // The same display mutated in place, pan changed: setDisplay only.
    held.pan.x = 5;
    view.rerender(<OcelliStackView pool={pool} entries={entries()} index={1} display={held} />);
    await act(async () => undefined);
    expect(calls.slice(5)).toEqual(["setDisplay 2"]);

    // The same display mutated in place, window set: setDisplay only.
    held.window = { center: 20, width: 40 };
    view.rerender(<OcelliStackView pool={pool} entries={entries()} index={1} display={held} />);
    await act(async () => undefined);
    expect(calls.slice(6)).toEqual(["setDisplay 2"]);

    // Each remaining field mutated in place alone: one setDisplay per step.
    const steps: [string, () => void][] = [
      ["invert", () => { held.invert = !held.invert; }],
      ["window.center", () => { if (held.window !== null) held.window.center = 30; }],
      ["window.width", () => { if (held.window !== null) held.window.width = 50; }],
      ["window.fn", () => { if (held.window !== null) held.window.fn = "sigmoid"; }],
      ["pan.y", () => { held.pan.y = 7; }],
    ];
    let seen = 7;
    for (const [field, mutate] of steps) {
      mutate();
      view.rerender(<OcelliStackView pool={pool} entries={entries()} index={1} display={held} />);
      await act(async () => undefined);
      expect(calls.slice(seen), field).toEqual(["setDisplay 2"]);
      seen += 1;
    }
  });

  it("forwards an entry that gains an unknown own key in place", async () => {
    const held = mutableEntries().slice(0, 1);
    const view = render(<OcelliStackView pool={pool} entries={held} index={0} display={display()} />);
    await act(async () => undefined);
    const calls = made[0]?.calls ?? [];
    expect(calls).toEqual(["setDisplay 1", "setStack 1", "show 0"]);

    const only = held[0];
    if (only === undefined) throw new Error("the fixture has no entry");
    Object.defineProperty(only, "typo", { value: undefined });
    view.rerender(<OcelliStackView pool={pool} entries={held} index={0} display={display()} />);
    await act(async () => undefined);
    expect(calls.slice(3)).toEqual(["setStack 1", "show 0"]);
  });

  it("forwards a display, window or pan that gains an unknown own key in place", async () => {
    // Each in-place typo must reach the core setter, which refuses it. Each
    // case starts from a valid display, because a key that is already invalid
    // does not change when a second typo lands.
    for (const name of ["display", "window", "pan"] as const) {
      const held: MutableDisplay = { ...mutableDisplay(), window: { center: 20, width: 40 } };
      const view = render(<OcelliStackView pool={pool} entries={entries()} index={0} display={held} />);
      await act(async () => undefined);
      const calls = made[made.length - 1]?.calls ?? [];
      expect(calls, name).toEqual(["setDisplay 1", "setStack 2", "show 0"]);

      const target = name === "display" ? held : name === "window" ? held.window : held.pan;
      if (target === null) throw new Error("the fixture has no window");
      Object.defineProperty(target, "typo", { value: undefined });
      view.rerender(<OcelliStackView pool={pool} entries={entries()} index={0} display={held} />);
      await act(async () => undefined);
      expect(calls.slice(3), name).toEqual(["setDisplay 1"]);
      view.unmount();
    }
  });

  it("does not serialise the stack again on an index-only re-render", async () => {
    const stack: StackEntry[] = Array.from({ length: 300 }, (_, i) => ({
      url: `http://ocelli.test/${i}.dcm`,
      frame: 0,
    }));
    // The cine case: the app holds both props and only `index` moves.
    const held = mutableDisplay();
    const view = render(<OcelliStackView pool={pool} entries={stack} index={0} display={held} />);
    await act(async () => undefined);
    expect(made[0]?.calls).toEqual(["setDisplay 1", "setStack 300", "show 0"]);

    const stringify = vi.spyOn(JSON, "stringify");
    try {
      view.rerender(<OcelliStackView pool={pool} entries={stack} index={1} display={held} />);
      await act(async () => undefined);
      expect(made[0]?.calls.slice(3)).toEqual(["show 1"]);
      expect(stringify).not.toHaveBeenCalled();
    } finally {
      stringify.mockRestore();
    }
  });
});
