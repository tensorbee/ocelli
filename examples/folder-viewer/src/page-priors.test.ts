import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import * as ts from "typescript";
import { describe, expect, it } from "vitest";

const html = readFileSync(new URL("./page.html", import.meta.url), "utf8");
const script = html.slice(html.lastIndexOf("<script>") + 8, html.lastIndexOf("</script>"));
const parsed = ts.createSourceFile("page.js", script, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const functions = new Map(parsed.statements.filter(ts.isFunctionDeclaration).map(node => [
  node.name!.text, node.getText(parsed),
]));

function filters(patient: string, date: string): unknown {
  const api = createContext({});
  runInContext(["priorStudyDate", "priorStudyFilters"].map(name => {
    const body = functions.get(name);
    if (!body) throw new Error(`Missing page function ${name}`);
    return body;
  }).join("\n"), api);
  const read = api.priorStudyFilters;
  if (typeof read !== "function") throw new Error("Page filters unavailable");
  return read(patient, date);
}

describe("prior study search filters", () => {
  it("sends one exact Patient ID and an ordered closed DICOM date range", () => {
    expect(filters("  F257-SYNTHETIC ", "20000201-20000229")).toEqual({
      filters: [["PatientID", "F257-SYNTHETIC"], ["StudyDate", "20000201-20000229"]],
    });
  });

  it("supports an exact date, same-day interval and no date", () => {
    expect(filters("F257-SYNTHETIC", "20000229")).toMatchObject({
      filters: [["PatientID", "F257-SYNTHETIC"], ["StudyDate", "20000229"]],
    });
    expect(filters("F257-SYNTHETIC", "20000229-20000229")).toHaveProperty("filters");
    expect(filters("F257-SYNTHETIC", "")).toMatchObject({ filters: [["PatientID", "F257-SYNTHETIC"]] });
  });

  it.each(["", "  ", "F257*", "F257?", "F257\\alternate", "F257,alternate", "F257\n", "F257\t", "A".repeat(65)])(
    "refuses a nonliteral Patient ID %j with a value-free error",
    (patient) => {
      expect(filters(patient, "")).toEqual({ error: "Enter one Patient ID of up to 64 characters." });
    },
  );

  it.each(["19000229", "20000431", "2000-02-29", "20000229-", "-20000201", "20000229-20000201"])(
    "refuses an invalid or open date selection %j",
    (date) => {
      expect(filters("F257-SYNTHETIC", date)).toEqual({
        error: "Enter a date as YYYYMMDD or an ordered range as YYYYMMDD-YYYYMMDD.",
      });
    },
  );
});

interface StudyRow {
  studyUid: string;
  studyDate?: string;
}
interface StudyOptions {
  filters?: string[][];
  includeFields?: string[];
  limit?: number;
  offset?: number;
  signal: AbortSignal;
}
type Search = (options: StudyOptions) => Promise<{ rows: StudyRow[] }>;

function searchPage(searchStudies: Search) {
  const next = { hidden: true };
  const rendered: { labels: string[]; message: string } = { labels: [], message: "" };
  const provider = { searchStudies };
  const context = createContext({
    document: {
      getElementById(id: string) {
        return id === "prior-next-page" ? next : { replaceChildren() { rendered.labels = []; } };
      },
    },
    PRIOR_STUDY_PAGE_SIZE: 25,
    PRIOR_STUDY_MAX_OFFSET: 975,
    AbortController,
    remoteEpoch: 0,
    remoteBrowseOwner: null,
    remoteFetchOwner: null,
    remoteStudyPage: null,
    remoteStagedMeta: null,
    remoteProvider: provider,
    remoteProviderFor: async () => provider,
    remoteState(message: string) { rendered.message = message; },
    remoteError() { rendered.message = "refused"; },
    remoteShow(rows: StudyRow[], label: (row: StudyRow) => string) { rendered.labels = rows.map(label); },
  });
  runInContext(["remoteClearBrowse", "remoteBeginBrowse", "remoteBrowseCurrent", "remoteOpenStudies"].map(name => {
    const body = functions.get(name);
    if (!body) throw new Error(`Missing page function ${name}`);
    return body;
  }).join("\n"), context);
  const openStudies = context.remoteOpenStudies;
  if (typeof openStudies !== "function") throw new Error("Study search unavailable");
  return {
    open: (query: string[][] | null, offset?: number) => openStudies(query, offset),
    next,
    rendered,
  };
}

describe("prior study result ownership", () => {
  it("requests only one page and exposes the next control through the 1,000-row bound", async () => {
    const query = [["PatientID", "F257-SYNTHETIC"]];
    const observed: StudyOptions[] = [];
    const page = searchPage(async (options) => {
      observed.push(options);
      return { rows: Array.from({ length: 25 }, (_, index) => ({ studyUid: `2.25.${index + 1}` })) };
    });
    await page.open(query, 950);
    expect(observed[0]).toMatchObject({ filters: query, limit: 25, offset: 950, includeFields: ["00080020"] });
    expect(page.next.hidden).toBe(false);
    expect(page.rendered.labels[0]).toBe("2.25.1 · Unknown study date");

    await page.open(query, 975);
    expect(observed[1]).toMatchObject({ offset: 975, limit: 25 });
    expect(page.next.hidden).toBe(true);
  });

  it("shows the short page and refuses an overlong response without publishing it", async () => {
    const query = [["PatientID", "F257-SYNTHETIC"]];
    const first = { studyUid: "2.25.1", studyDate: "20000229" };
    const page = searchPage(async ({ offset }) => ({
      rows: offset === 0 ? [first] : Array.from({ length: 26 }, () => first),
    }));
    await page.open(query);
    expect(page.rendered.labels).toEqual(["2.25.1 · 20000229"]);
    expect(page.next.hidden).toBe(true);
    await page.open(query, 25);
    expect(page.rendered.labels).toEqual([]);
    expect(page.rendered.message).toBe("The DICOMweb service returned too many studies for this page.");
    expect(page.next.hidden).toBe(true);
  });

  it("keeps a newer list and status when an aborted provider attempt rejects late", async () => {
    let rejectOlder!: (error: Error) => void;
    let beganOlder!: () => void;
    const started = new Promise<void>((resolve) => { beganOlder = resolve; });
    let oldSignal: AbortSignal | undefined;
    const page = searchPage(async ({ offset, signal }) => {
      if (offset === 0) {
        oldSignal = signal;
        beganOlder();
        return await new Promise((_, reject) => { rejectOlder = reject; });
      }
      return { rows: [{ studyUid: "2.25.2", studyDate: "20000229" }] };
    });
    const older = page.open([["PatientID", "F257-SYNTHETIC"]]);
    await started;
    await page.open([["PatientID", "F257-OTHER-SYNTHETIC"]], 25);
    expect(oldSignal?.aborted).toBe(true);
    rejectOlder(new Error("synthetic service error"));
    await older;
    expect(page.rendered).toEqual({ labels: ["2.25.2 · 20000229"], message: "Choose a study." });
  });
});
