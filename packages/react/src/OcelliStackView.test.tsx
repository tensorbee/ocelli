// @vitest-environment jsdom
/**
 * F-301 AC23. `useStackView` makes one view per mount and destroys it on
 * unmount. `OcelliStackView` calls `setStack` only when `entries` changes
 * by value, `show` when `index` changes, and `setDisplay` when `display`
 * changes by value. `createStackView` is replaced by a recorder, so the
 * test counts calls and draws nothing.
 */
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { StackDecodePool, StackDisplay, StackEntry, StackView } from "@ocelli/core";

interface Recorded {
  readonly calls: string[];
  readonly host: HTMLElement;
}

const made: Recorded[] = [];

vi.mock("@ocelli/core", () => ({
  createStackView(host: HTMLElement): StackView {
    const record: Recorded = { calls: [], host };
    made.push(record);
    let length = 0;
    const view = {
      host,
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
