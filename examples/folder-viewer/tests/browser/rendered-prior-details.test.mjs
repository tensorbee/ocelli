import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { extractRenderedWorkflows, validateRenderedWorkflows } from "./rendered-workflows.mjs";

const text = await readFile(new URL("../../src/more.html", import.meta.url), "utf8");
const collect = (edit = () => {}) => {
  const dom = new JSDOM(text, { url: "http://127.0.0.1:8022/more", runScripts: "outside-only" });
  try {
    // Static DOM shape and hidden attributes only. A real browser must
    // independently settle details, visibility, and candidate controls.
    const { window } = dom;
    const { document, HTMLElement } = window;
    HTMLElement.prototype.checkVisibility = function () { return !this.closest("[hidden]"); };
    HTMLElement.prototype.getClientRects = function () { return [{}]; };
    edit(document);
    return globalThis.structuredClone(window.eval(`(${extractRenderedWorkflows.toString()})()`));
  } finally {
    dom.window.close();
  }
};

const priorRows = ["prior-study-reading"];
const groundedRows = ["segmentation-display", "rendered-capture-documents", "presentation-state-provenance"];
const check = document => validateRenderedWorkflows(document, [...priorRows, ...groundedRows]);

test("one production More row contains three distinct prior workflow leaves", () => {
  const rows = check(collect()).filter(row => priorRows.includes(row.moreRow));
  assert.deepEqual(rows.map(row => row.workflow), ["prior-search", "prior-two-cell-reading", "prior-retire-reopen"]);
  for (const row of rows) {
    assert.deepEqual(row.sources, ["dicomweb"]);
    assert.equal(row.delivery, "partial");
    assert.equal(row.reference.method, "unverified");
    assert.equal(row.reference.locator, undefined);
    const tiers = row.workflow === "prior-search" ? ["not-applicable", "not-applicable", "not-applicable"]
      : ["unmeasured", "unmeasured", "available"];
    assert.deepEqual(Object.values(row.tiers).map(tier => tier.state), tiers);
  }
});

test("a hidden source label or extra evidence panel cannot qualify the row", () => {
  const hidden = collect(document => {
    document.querySelector('[data-workflow-leaf="prior-search"] [data-workflow-source]').hidden = true;
  });
  assert.throws(() => check(hidden), /no visible admitted source/);
  const repeated = collect(document => {
    const evidence = document.querySelector('[data-workflow-leaf="prior-search"] [data-reference-method]');
    evidence.after(evidence.cloneNode(true));
  });
  assert.throws(() => check(repeated), /missing its visible reference/);
});

test("document and segmentation routes preserve their separate admitted source and observed tier", () => {
  const rows = new Map(check(collect()).filter(row => groundedRows.includes(row.moreRow)).map(row => [row.workflow, row]));
  const cases = [
    ["segmentation-acquired-binary", "segmentation-display", ["local"], ["C"]],
    ["segmentation-mpr-planar", "segmentation-display", ["local"], ["C"]],
    ["segmentation-acquired-contour", "segmentation-display", ["local"], ["C"]],
    ["segmentation-acquired-surface", "segmentation-display", ["local"], ["C"]],
    ["segmentation-mpr-opaque-surface", "segmentation-display", ["local"], ["A"]],
    ["segmentation-mpr-remote-outline", "segmentation-display", ["dicomweb"], ["A"]],
    ["capture-local-stack", "rendered-capture-documents", ["local"], ["C"]],
    ["capture-remote-stack", "rendered-capture-documents", ["dicomweb"], ["C"]],
    ["capture-volume", "rendered-capture-documents", ["local", "dicomweb"], ["A", "C"]],
    ["documents-workflow", "rendered-capture-documents", ["local"], []],
    ["gsps-apply-scoped", "presentation-state-provenance", ["local"], ["C"]],
    ["gsps-export-scoped", "presentation-state-provenance", ["local"], ["C"]],
  ];
  assert.deepEqual([...rows.keys()], cases.map(([key]) => key));
  for (const [key, moreRow, sources, available] of cases) {
    const row = rows.get(key);
    assert.equal(row.moreRow, moreRow);
    assert.equal(row.delivery, "partial");
    assert.deepEqual(row.sources, sources);
    assert.equal(row.reference.method, "unverified");
    assert.equal(row.reference.version, "5.8.2");
    assert.equal(row.reference.locator, undefined);
    assert.ok(row.reference.reason);
    const tiers = ["A", "B", "C"].map(tier => available.length === 0 ? "not-applicable"
      : available.includes(tier) ? "available" : "unmeasured");
    assert.deepEqual(Object.values(row.tiers).map(tier => tier.state), tiers);
  }
});
