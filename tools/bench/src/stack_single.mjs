/* global window, document, performance */
// F-322. One Study panel, no playback or prefetch. Keep the first
// application opening separate from both types of subsequent single step.
import assert from "node:assert/strict";

export function processCost(before, after, count) {
  assert.ok(Number.isInteger(count) && count > 0);
  const stable = before.processes.length === after.processes.length &&
    after.processes.every(({ id, type }, i) =>
      id === before.processes[i].id && type === before.processes[i].type);
  const cpuSeconds = stable ? after.processes.reduce((sum, proc, i) => {
    const delta = proc.cpuTime - before.processes[i].cpuTime;
    assert.ok(delta >= 0);
    return sum + delta;
  }, 0) : null;
  const rss = (sample) => sample.processes.reduce((sum, p) => sum + p.rssKiB, 0);
  return { cpuSeconds, cpuMsPerFrame: stable ? cpuSeconds * 1000 / count : null,
    rssKiB: rss(after), rssDeltaKiB: rss(after) - rss(before) };
}

export async function singleView(page, engine, counts, before, sample, dpr) {
  const actions = [];
  const settle = async (name, advanced, index, expectedFetches) => {
    await page.waitForFunction((index) => {
      const views = window.readTrial();
      return views.length === 1 && views[0].rows.at(-1)?.index === index;
    }, index);
    // Keep the compositor and UI work in the CPU interval. The frame
    // timestamp is already captured, so this does not inflate latency.
    await page.waitForTimeout(250);
    const after = await sample();
    const view = await page.evaluate(() => {
      if (window.lostFocus || !document.hasFocus() || document.hidden) throw new Error("focus lost");
      const { state, source, ...view } = window.readTrial()[0];
      return { ...view, geometry: window.legacyGeometry()[0] ?? { state, source } };
    });
    assert.equal(view.width, 512);
    assert.equal(view.height, 512);
    const extent = engine === "legacy" ? 512 : 512 * dpr;
    assert.deepEqual(view.device, [extent, extent]);
    assert.equal(view.rows.length, actions.length + 1);
    const frame = view.rows.at(-1);
    assert.equal(frame.index, index);
    assert.deepEqual(frame.css, [512, 512]);
    assert.deepEqual(frame.device, view.device);
    assert.ok(frame.end >= frame.start && frame.start >= advanced);
    if (engine === "ocelli") assert.equal(frame.resident, name === "return");
    assert.deepEqual([...counts.values()], Array.from({ length: 200 }, (_, i) => Number(i < expectedFetches)));
    actions.push({ name, index, advanced, frame, geometry: view.geometry, elapsedMs: frame.end - advanced,
      requestMs: frame.end - frame.start, after, ...processCost(before, after, 1) });
    before = after;
  };
  await settle("open", 0, 0, 1);
  for (const [button, index] of [["Next slice", 1], ["Previous slice", 0]]) {
    const advanced = await page.evaluate((label) => {
      const button = document.querySelector('[aria-label="' + label + '"]');
      if (!button || button.disabled) throw new Error("slice button unavailable");
      const start = performance.now();
      button.click();
      return start;
    }, button);
    await settle(index === 1 ? "next" : "return", advanced, index, 2);
  }
  return actions;
}
