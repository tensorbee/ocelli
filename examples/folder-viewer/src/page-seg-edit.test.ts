import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { describe, expect, it, vi } from "vitest";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const script = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", script, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration)
  .map(node => [node.name!.text, node.getText(parsed)]));

function page(names: string[], globals: Record<string, unknown>) {
  const context = createContext({ ...globals });
  for (const name of names) {
    const text = functions.get(name);
    if (!text) throw new Error("Missing page function " + name);
    runInContext(text, context);
  }
  return context;
}

describe("working segmentation page ownership", () => {
  it("guards a shared edit and its history while a sibling is filtering", async () => {
    const vp = { cell: 0, seriesKey: "s", interpolation: 0 };
    const sibling = { cell: 1, seriesKey: "s", displayFilter: 612, grey: { filterCode: 0 } };
    const context = page(["segEditorPresentationReason", "segEditorReason", "runSegEdit", "filterStack", "filterReason"], {
      viewports: [vp, sibling], vp, sibling, currentImage: () => ({ info: {} }),
      remoteOwns: () => false, remoteOwnerAt: () => null, mprCell: () => false, videoImage: () => false,
      drawable: () => true, segEditUnavailable: new Set(), segEditJob: null, segNotice: {}
    });
    expect(runInContext("segEditorReason(vp)", context)).toContain("every viewport");
    sibling.grey.filterCode = 612;
    sibling.displayFilter = 0;
    for (const kind of ["undo", "redo"]) {
      await expect(runInContext(`runSegEdit(vp, { kind: "${kind}" }, null,
        { session: { series: { key: "s" } }, owner: { cell: 0 } })`, context)).resolves.toBe(false);
    }
    sibling.grey.filterCode = 0;
    expect(runInContext("segEditorReason(vp)", context)).toBe("");
    runInContext("vp.presentationState = {}", context);
    expect(runInContext("filterReason(vp)", context)).toContain("presentation state");
  });

  it("keeps pending GSPS editable and blocks only the applied presentation and its held history", async () => {
    const image = { info: { monochrome: true } };
    const remove = vi.fn();
    const sync = vi.fn();
    const notice = { textContent: "" };
    const vp = { cell: 0, interpolation: 0, pendingPresentation: { abort: { abort: vi.fn() } } };
    const plain = { ...vp, cell: 1, pendingPresentation: null };
    const context = page(["segEditorPresentationReason", "segEditorReason", "runSegEdit", "retirePresentation"], {
      currentImage: () => image, remoteOwns: () => false, mprCell: () => false,
      videoImage: () => false, drawable: () => true, segEditUnavailable: new Set(),
      viewports: [vp, plain], activeCell: 0, segEditJob: null, historyLocked: () => false,
      syncSegEditor: sync, syncFilter: vi.fn(), segNotice: notice, vp, plain, remove
    });
    const reason = "Clear the presentation state to edit a segmentation.";
    expect(runInContext("segEditorReason(vp)", context)).toBe("");
    runInContext("vp.presentationState = { root: { remove }, canvas: { width: 2, height: 2 } }", context);
    expect(runInContext("segEditorReason(vp)", context)).toBe(reason);
    expect(runInContext("segEditorReason(plain)", context)).toBe("");
    await expect(runInContext('runSegEdit(vp, { kind: "brush" })', context)).resolves.toBe(false);
    await expect(runInContext('runSegEdit(plain, { kind: "undo" }, null, { owner: { cell: 0 } })', context))
      .resolves.toBe(false);
    expect(notice.textContent).toBe(reason);
    expect(runInContext("retirePresentation(vp)", context)).toBe(true);
    expect(remove).toHaveBeenCalledOnce();
    expect(sync).toHaveBeenCalledOnce();
    expect(runInContext("segEditorReason(vp)", context)).toBe("");
  });

  it("reports BINARY SEG renumbering and omitted original IDs in both export encodings", async () => {
    expect(html.match(/<select id="seg-colour">([\s\S]*?)<\/select>/)?.[1])
      .toContain('<option value="none">No colour</option>');
    const fetch = vi.fn().mockResolvedValue(new Response("seg-export-missing-colour", {
      status: 400, headers: { "X-Ocelli-Error": "seg-export-missing-colour", "X-Ocelli-Seg-Skipped": "bits:0801" }
    }));
    const context = page(["segExportIds", "segExportSkipped", "segEditReply"], { fetch, PAGE_TOKEN: "page" });
    expect(runInContext('segExportIds("1:1,17:2", true)', context)).toBe("17 → 2");
    expect(runInContext('segExportIds("bits:010001", true)', context)).toBe("17 → 2");
    expect(runInContext('segExportIds("1,2,3,4,5,6")', context)).toBe("1, 2, 3, 4, 5 and 1 more");
    await expect(runInContext('segEditReply("/seg-export", {})', context))
      .rejects.toThrow("Segments without a colour skipped: 4, 9.");
  });

  it("retries the exact request token after a lost transport but preserves a named refusal", async () => {
    const fetch = vi.fn()
      .mockRejectedValueOnce(new Error("lost transport"))
      .mockResolvedValueOnce(new Response(null, { status: 200 }))
      .mockResolvedValueOnce(new Response("The segmentation revision changed.", {
        status: 409, headers: { "X-Ocelli-Error": "seg-stale" }
      }));
    const context = page(["segEditReply"], { fetch, PAGE_TOKEN: "page", retry: () => true });
    await runInContext('segEditReply("/seg-edit", { revision: "1", token: "12" }, retry)', context);
    expect(fetch.mock.calls[1]).toEqual(fetch.mock.calls[0]);
    await expect(runInContext('segEditReply("/seg-edit", { revision: "1", token: "13" }, retry)', context))
      .rejects.toThrow("seg-stale");
    expect(fetch).toHaveBeenCalledTimes(3);
  });

  it("stops a first-session request if the folder changes while the sources are held", async () => {
    const source = { frame: 0 };
    const series = { key: "uid:2.25.264", images: [source, source] };
    const session = { series, generation: 3, revision: "0" };
    const request = vi.fn();
    const context = page(["segSessionCurrent", "requestSegEdit"], {
      currentGeneration: 3, segEditSessions: new Map([[series.key, session]]),
      segEditReply: request, source, session,
      segHeldFrame: vi.fn(async () => {
        context.currentGeneration = 4;
        return { file: "held", frame: 0 };
      })
    });
    await expect(runInContext('requestSegEdit(session, 0, source, { kind: "undo" }, null, "", 12)', context))
      .resolves.toBeNull();
    expect(request).not.toHaveBeenCalled();
  });

  it("keeps one journal for the two stores and discards native redo after a mark commit", async () => {
    const image = { frame: 0 };
    const series = { key: "uid:2.25.264" };
    const session = { series, generation: 3, owner: { cell: 0, image } };
    const undo: unknown[] = [{}];
    const redo = [{ session }, { session }, {}];
    const request = vi.fn(async () => {});
    const context = page(["segSessionCurrent", "editorialCommit", "commitAnnotationHistory"], {
      editorialUndo: undo, editorialRedo: redo, annState: null, currentGeneration: 3,
      segEditSessions: new Map([[series.key, session]]), requestSegEdit: request,
      session, segEditToken: 0
    });
    runInContext("commitAnnotationHistory({ records: [], undo: [], redo: [] })", context);
    await runInContext("session.redoReset", context);
    expect(undo).toHaveLength(2);
    expect(redo).toHaveLength(0);
    expect(request).toHaveBeenCalledExactlyOnceWith(session, 0, image, { kind: "discard-redo" }, null, "", 1);
  });
});
