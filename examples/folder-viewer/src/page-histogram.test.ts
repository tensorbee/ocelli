import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { expect, it, vi } from "vitest";

it("publishes a new frame's histogram when it shares an earlier frame's file re-post", async () => {
  const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
  const script = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
  const page = ts.createSourceFile("page.js", script, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
  const names = new Set(["histogramToken", "histogramSelect", "histogramCommitTarget", "askHistogram"]);
  const functions = page.statements.filter(ts.isFunctionDeclaration)
    .filter(node => node.name && names.has(node.name.text));
  expect(functions).toHaveLength(names.size);

  const file = {};
  const filePosts = new Map([[file, "old"]]);
  let target = { image: { file, frame: 0 }, note: null, vp: { drawnKey: 0 } };
  let replaceId!: (id: string) => void;
  const posted = new Promise<string>(resolve => { replaceId = resolve; });
  const ensureFile = vi.fn(() => filePosts.get(file) ?? posted);
  const counts = Array.from({ length: 256 }, (_, i) => i === 5 ? 4 : 0);
  const fetch = vi.fn((_url: string, request: { headers: Record<string, string> }) =>
    request.headers["X-Ocelli-File"] === "old"
      ? { ok: false, status: 410 }
      : { ok: true, status: 200, json: () => ({ bins: 256, min: 0, max: 255, counts }) });
  const paint = vi.fn();
  const context = createContext({
    document: { body: { classList: { contains: () => false } } },
    filePosts, openFiles: new Set([file]), ensureFile, fetch,
    histogram: { generation: 0, issued: null, committed: null, selection: null },
    histogramTarget: () => target, noteKey: (image: { frame: number }) => image.frame,
    HISTOGRAM_BINS: 256, histogramPaintBars: paint, histogramPaintBand: () => {},
    histogramCaption: () => "second frame", histogramNote: () => {},
  });
  runInContext(functions.map(node => node.getText(page)).join("\n"), context);
  const first = runInContext("askHistogram()", context) as Promise<void>;
  await vi.waitFor(() => expect(ensureFile).toHaveBeenCalledTimes(2));
  target = { image: { file, frame: 1 }, note: null, vp: { drawnKey: 1 } };
  const second = runInContext("askHistogram()", context) as Promise<void>;
  await vi.waitFor(() => expect(ensureFile).toHaveBeenCalledTimes(3));
  filePosts.set(file, "replacement");
  replaceId("replacement");
  await Promise.all([first, second]);
  expect(fetch.mock.calls.map(([, { headers }]) =>
    [headers["X-Ocelli-Frame"], headers["X-Ocelli-File"]])).toEqual([["0", "old"], ["1", "replacement"]]);
  expect(paint).toHaveBeenCalledExactlyOnceWith(counts, "second frame");
});
