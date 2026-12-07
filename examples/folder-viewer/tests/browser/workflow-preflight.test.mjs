import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { stagedCaseAuthority, stagedMoreRows } from "./workflow-preflight.mjs";

test("the static More census detects duplicate leaves and duplicate source labels", async () => {
  const source = await readFile(new URL("../../src/more.html", import.meta.url), "utf8");
  const dom = new JSDOM(source, { url: "https://inventory.invalid/more" });
  try {
    const document = dom.window.document;
    const decoded = () => stagedMoreRows(document);
    const initial = decoded();
    const leaf = document.querySelector("[data-workflow-leaf]");
    const duplicate = leaf.cloneNode(true);
    leaf.after(duplicate);
    assert.throws(decoded, /invalid visible workflow/);
    duplicate.remove();
    const sourceLabel = leaf.querySelector("[data-workflow-source]");
    const duplicateSource = sourceLabel.cloneNode(true);
    sourceLabel.after(duplicateSource);
    assert.throws(decoded, /duplicate visible source modes/);
    duplicateSource.remove();
    assert.deepEqual(decoded(), initial);
  } finally {
    dom.window.close();
  }
});

test("case authority only reads registered producer dependencies and checks the staged selector", () => {
  const dom = new JSDOM('<button id="viewer-action"></button><template><button id="template-only"></button></template>');
  try {
    const entry = "examples/folder-viewer/tests/browser/registered.mjs";
    const modules = new Map([
      [entry, 'import { caseName } from "./producer.mjs"; console.log(caseName);'],
      ["examples/folder-viewer/tests/browser/producer.mjs", 'export const caseName = "physical-case"; // "comment-case"'],
      ["examples/folder-viewer/tests/browser/unrelated.mjs", 'export const caseName = "unrelated-case";'],
    ]);
    const assertCase = stagedCaseAuthority(dom.window.document, path => {
      assert.ok(modules.has(path), "unexpected module lookup");
      return modules.get(path);
    });
    const row = { workflow: "test-workflow", control: "#viewer-action" };
    const item = { case: "physical-case" };
    const invocation = { script: entry };
    assertCase(row, item, invocation);
    assertCase({ ...row, control: "#primary-control-elsewhere" }, item, invocation, "#viewer-action");
    assert.throws(() => assertCase(row, item, invocation, "#missing-companion"), /Images selector is absent/);
    assert.throws(() => assertCase(row, { case: "comment-case" }, invocation), /absent from its staged registered producer/);
    assert.throws(() => assertCase(row, { case: "unrelated-case" }, invocation), /absent from its staged registered producer/);
    assert.throws(() => assertCase({ ...row, control: "#template-only" }, item, invocation), /Images selector is absent/);
  } finally {
    dom.window.close();
  }
});
