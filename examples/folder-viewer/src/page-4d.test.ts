/** F-333. Run the folder page's actual frame-rail adapters and playback loop. */
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { describe, expect, it, vi } from "vitest";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const script = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", script, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration)
  .map((node) => [node.name!.text, node.getText(parsed)]));

function mapping() {
  const inverse = Array.from({ length: 96 }, (_, index) => {
    const logical = (index * 35) % 96;
    return [Math.floor(logical / 8), logical % 8];
  });
  const timeGroups = Array.from({ length: 12 }, (_, time) =>
    Array.from({ length: 8 }, (_, slice) => inverse.findIndex((pair) => pair[0] === time && pair[1] === slice)));
  return { images: inverse.map((_, index) => ({ index })), timeAxis: { inverse, timeGroups } };
}

function harness(globals: Record<string, unknown> = {}, more: string[] = []) {
  const series = mapping();
  const vp = { viewIndex: 0, paintedImage: null as { index: number } | null };
  const context = createContext({ seriesOf: () => series, activeViewport: () => vp,
    remoteOwns: () => false, currentImage: () => series.images[vp.viewIndex],
    displayedImage: () => vp.paintedImage ?? series.images[vp.viewIndex], sculpt: null, ...globals });
  for (const name of ["axisLayout", "axisForward", "axisInverse", "localFrameAxis",
    "displayedAxisIndex", "setAxisSlice", "setAxisTime", "showAxisIndex", "syncAxisControls", "nextIndex", "upcomingImage", ...more]) {
    const source = functions.get(name);
    if (!source) throw new Error(`Missing page function ${name}`);
    runInContext(source, context);
  }
  return { vp, series, context, call<T = unknown>(name: string, ...values: unknown[]): T {
    return (runInContext(name, context) as (...args: unknown[]) => T)(...values);
  } };
}

function tick() {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

describe("F-333 frame rail", () => {
  it("round trips all 96 positions of a shuffled display order", () => {
    const p = harness();
    expect(p.call("axisLayout", p.series)).toEqual({ fourD: true, slices: 8, times: 12 });
    expect(p.call("axisLayout", { images: p.series.images })).toEqual({ fourD: false });
    for (let time = 0; time < 12; time++) {
      for (let slice = 0; slice < 8; slice++) {
        const flat = p.call<number>("axisInverse", p.series, slice, time);
        expect((flat * 35) % 96).toBe(time * 8 + slice);
        expect(p.call("axisForward", p.series, flat)).toEqual({ slice, time });
      }
    }
    expect(p.call("axisInverse", p.series, 8, 0)).toBeNull();
  });

  it("changes only the requested axis and leaves a newer position intact after a late refusal", async () => {
    const p = harness();
    const initial = p.call<number>("axisInverse", p.series, 3, 7);
    const verified: number[] = [];
    p.context.commitLabels = () => verified.push(p.vp.viewIndex);
    p.vp.viewIndex = initial;
    p.vp.paintedImage = p.series.images[initial]!;
    let refuse!: (accepted: boolean) => void;
    const requested: number[] = [];
    p.context.showIndex = (_vp: unknown, index: number) => {
      requested.push(index);
      p.vp.viewIndex = index;
      return requested.length === 1 ? new Promise<boolean>((resolve) => { refuse = resolve; }) : Promise.resolve(true);
    };
    const earlier = p.call<Promise<boolean>>("setAxisSlice", p.vp, 5);
    expect(p.call("axisForward", p.series, p.vp.viewIndex)).toEqual({ slice: 5, time: 7 });
    const latest = await p.call<Promise<boolean>>("setAxisTime", p.vp, 10);
    expect(latest).toBe(true);
    refuse(false);
    expect(await earlier).toBe(false);
    expect(p.call("axisForward", p.series, p.vp.viewIndex)).toEqual({ slice: 3, time: 10 });
    expect(verified).toEqual([p.vp.viewIndex, p.vp.viewIndex]);
  });

  it("shows a refusal on the one-control path and hides local axes for volume mode", () => {
    const element = () => ({ hidden: true, textContent: "", value: "", max: "", disabled: true });
    const axisRails = element(), axisNote = element(), scrubber = element(), counter = element();
    const sliceCounter = element(), timeCounter = element(), sliceScrub = element(), timeScrub = element();
    const p = harness({ axisRails, axisNote, scrubber, counter, sliceCounter, timeCounter, sliceScrub, timeScrub });
    const chosen = p.call<number>("axisInverse", p.series, 4, 8);
    expect(p.call("syncAxisControls", p.vp, p.series, chosen)).toBe(true);
    expect(axisRails.hidden).toBe(false);
    expect(scrubber.hidden).toBe(true);
    expect(sliceCounter.textContent).toBe("Slice 5 / 8");
    expect(timeCounter.textContent).toBe("Time 9 / 12");
    expect(p.call("syncAxisControls", { ...p.vp, mprMode: "axial" }, p.series)).toBe(false);
    expect(axisRails.hidden).toBe(true);
    expect(p.call("syncAxisControls", p.vp, { images: p.series.images, timeError: "temporal-gap" })).toBe(false);
    expect(axisNote.textContent).toContain("temporal-gap");
    expect(counter.hidden).toBe(false);
    expect(scrubber.hidden).toBe(false);
  });

  it("wraps Time through the same next-index provider and resumes from a newer user jump", async () => {
    const p = harness({ performance, playing: false, playToken: 0, playLate: false,
      ICON_PAUSE: "", playButton: { setAttribute: vi.fn(), classList: { add: vi.fn() } },
      syncCineLine: vi.fn(), videoImage: () => false, fileInterval: () => null, stepInterval: () => 2,
      delay: () => Promise.resolve(),
    }, ["startPlay"]);
    const initial = p.call<number>("axisInverse", p.series, 6, 11);
    const wrapped = p.call<number>("axisInverse", p.series, 6, 0);
    const jumped = p.call<number>("axisInverse", p.series, 1, 4);
    const afterJump = p.call<number>("axisInverse", p.series, 1, 5);
    p.vp.viewIndex = initial;
    p.vp.paintedImage = p.series.images[initial]!;
    expect(p.call("nextIndex", p.vp)).toBe(wrapped);
    expect(p.call("upcomingImage", p.vp)).toBe(p.series.images[wrapped]);
    expect(wrapped).not.toBe((initial + 1) % 96);
    let release!: (value: boolean) => void;
    const requested: number[] = [];
    p.context.showIndex = (_vp: unknown, index: number) => {
      requested.push(index);
      p.vp.viewIndex = index;
      if (requested.length === 1) return new Promise<boolean>((resolve) => { release = resolve; });
      p.context.playing = false;
      return Promise.resolve(true);
    };
    p.call("startPlay");
    expect(requested).toEqual([wrapped]);
    p.vp.viewIndex = jumped;
    p.vp.paintedImage = p.series.images[jumped]!;
    release(false);
    await tick();
    expect(requested).toEqual([wrapped, afterJump]);
  });
});
