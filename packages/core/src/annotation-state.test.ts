import { describe, expect, it } from "vitest";

import {
  ANNOTATION_HISTORY_CAP,
  annotationsForFrame,
  createAnnotationState,
  putAnnotation,
  putAnnotations,
  redoAnnotation,
  refreshAnnotations,
  removeAnnotation,
  undoAnnotation,
  type AnnotationRecord,
  type AnnotationState,
} from "./annotation-state.js";
import type { ContentItem } from "./sr.js";

const length: ContentItem["concept"] = {
  scheme: "SCT",
  value: "410668003",
  meaning: "Length",
};

function report(number: number): ContentItem {
  return {
    relationship: null,
    valueType: "CONTAINER",
    concept: { scheme: "DCM", value: "126000", meaning: "Imaging Measurement Report" },
    children: [
      {
        relationship: "CONTAINS",
        valueType: "NUM",
        concept: length,
        number,
        unit: "mm",
        children: [],
      },
    ],
  };
}

function storedNumber(state: AnnotationState, id: string): number | null {
  const record = state.records.find((item) => item.id === id);
  const child = record?.tree.children[0];
  if (child?.valueType !== "NUM") {
    return null;
  }
  return child.number;
}

function put(
  state: AnnotationState,
  id: string,
  frameOfReference: string,
  number: number,
): AnnotationState {
  const next = putAnnotation(state, id, frameOfReference, report(number));
  expect(next).not.toBeNull();
  if (next === null) {
    throw new Error("put");
  }
  return next;
}

/**
 * A closed ring as one per-mark group under the record's CONTAINER root.
 * POLYLINE graphic data is PS3.3 C.18.6.1.2, at least two (column,row) pairs.
 */
function ring(points: number): ContentItem {
  const coordinates: number[][] = [];
  for (let index = 0; index < points; index += 1) {
    const angle = (2 * Math.PI * index) / points;
    coordinates.push([Math.cos(angle), Math.sin(angle)]);
  }
  return {
    relationship: null,
    valueType: "CONTAINER",
    concept: { scheme: "DCM", value: "125007", meaning: "Measurement Group" },
    children: [
      {
        relationship: "CONTAINS",
        valueType: "SCOORD",
        concept: length,
        graphic: "POLYLINE",
        points: coordinates,
        children: [],
      },
    ],
  };
}

function ringPut(
  state: AnnotationState,
  id: string,
  frameOfReference: string,
  points: number,
): AnnotationState {
  const next = putAnnotation(state, id, frameOfReference, ring(points));
  expect(next).not.toBeNull();
  if (next === null) {
    throw new Error("ring put");
  }
  return next;
}

/**
 * One CODE child under the record's CONTAINER root, a CODE content item
 * whose code is the PS3.3 C.18.2 Code Macro. The code reuses the Length
 * concept.
 */
function coded(): ContentItem {
  return {
    relationship: null,
    valueType: "CONTAINER",
    concept: { scheme: "DCM", value: "125007", meaning: "Measurement Group" },
    children: [
      {
        relationship: "CONTAINS",
        valueType: "CODE",
        concept: length,
        code: length,
        children: [],
      },
    ],
  };
}

/**
 * Every record list, every history stack, every stored record and its tree
 * the store hands back is frozen, docs/lld/public-api.md:377. Every route
 * that writes the state runs its result through here, so a route that
 * skips the freeze fails.
 */
function expectFrozenState(state: AnnotationState): void {
  expect(Object.isFrozen(state.records)).toBe(true);
  expect(Object.isFrozen(state.undo)).toBe(true);
  expect(Object.isFrozen(state.redo)).toBe(true);
  const lists: readonly (readonly AnnotationRecord[])[] = [
    state.records,
    ...state.undo,
    ...state.redo,
  ];
  for (const list of lists) {
    expect(Object.isFrozen(list)).toBe(true);
    for (const record of list) {
      expect(Object.isFrozen(record)).toBe(true);
      expect(Object.isFrozen(record.tree)).toBe(true);
    }
  }
}

function reachableRecords(state: AnnotationState): Set<AnnotationRecord> {
  const seen = new Set<AnnotationRecord>();
  const walk = (list: readonly AnnotationRecord[]) => {
    for (const record of list) {
      seen.add(record);
    }
  };
  walk(state.records);
  for (const entry of state.undo) {
    walk(entry);
  }
  for (const entry of state.redo) {
    walk(entry);
  }
  return seen;
}

describe("annotation state", () => {
  it("lists records for one frame of reference in insertion order", () => {
    let state = createAnnotationState();
    state = put(state, "a", "1.2.3", 1);
    state = put(state, "b", "1.2.3", 2);
    state = put(state, "c", "1.2.4", 3);
    expect(annotationsForFrame(state, "1.2.3")?.map((record) => record.id)).toEqual(["a", "b"]);
    expect(annotationsForFrame(state, "1.2.4")?.map((record) => record.id)).toEqual(["c"]);
    const listed = annotationsForFrame(state, "1.2.3");
    expect(listed?.[0]).not.toBe(state.records[0]);
    // A listed record is a fresh copy, and the fresh copy is not frozen,
    // unlike a record read off the state's records or history.
    expect(Object.isFrozen(listed?.[0])).toBe(false);
    expect(Object.isFrozen(state.records[0])).toBe(true);
  });

  it("replaces the same id and keeps the new number", () => {
    let state = createAnnotationState();
    state = put(state, "a", "1.2.3", 1);
    state = put(state, "a", "1.2.3", 4);
    const listed = annotationsForFrame(state, "1.2.3");
    expect(listed).toHaveLength(1);
    expect(storedNumber(state, "a")).toBe(4);
  });

  it("undoes two puts back to empty and then refuses", () => {
    let state = createAnnotationState();
    expect(undoAnnotation(state)).toBeNull();
    state = put(state, "a", "1.2.3", 1);
    state = put(state, "b", "1.2.3", 2);
    const once = undoAnnotation(state);
    expect(once?.records.map((record) => record.id)).toEqual(["a"]);
    expectFrozenState(once as AnnotationState);
    const twice = once === null ? null : undoAnnotation(once);
    expect(twice?.records).toEqual([]);
    expectFrozenState(twice as AnnotationState);
    expect(twice === null ? null : undoAnnotation(twice)).toBeNull();
  });

  it("redoes one undo and drops redo after a new put", () => {
    let state = createAnnotationState();
    state = put(state, "a", "1.2.3", 1);
    state = put(state, "b", "1.2.3", 2);
    const undone = undoAnnotation(state);
    expect(undone).not.toBeNull();
    if (undone === null) {
      return;
    }
    const redone = redoAnnotation(undone);
    expect(redone?.records.map((record) => record.id)).toEqual(["a", "b"]);
    expectFrozenState(redone as AnnotationState);
    const replaced = put(undone, "c", "1.2.3", 5);
    expect(redoAnnotation(replaced)).toBeNull();
  });

  it("refuses a blank id and a tree the content tree refuses", () => {
    const state = createAnnotationState();
    const records = state.records;
    expect(putAnnotation(state, "", "1.2.3", report(1))).toBeNull();
    expect(putAnnotation(state, "a", "", report(1))).toBeNull();
    const refused: ContentItem = {
      relationship: "CONTAINS",
      valueType: "CONTAINER",
      concept: length,
      children: [],
    };
    expect(putAnnotation(state, "a", "1.2.3", refused)).toBeNull();
    expect(state.records).toBe(records);
    expect(state.undo).toHaveLength(0);
    const input = report(1);
    const stored = putAnnotation(state, "a", "1.2.3", input);
    expect(stored?.records[0]?.tree).not.toBe(input);
    expect(state.records).toBe(records);
  });

  it("removes one record as one history entry and clears a non-empty redo", () => {
    let state = createAnnotationState();
    state = put(state, "a", "1.2.3", 1);
    state = put(state, "b", "1.2.3", 2);
    const removed = removeAnnotation(state, "b");
    expect(removed?.records.map((record) => record.id)).toEqual(["a"]);
    expect(removed?.undo).toHaveLength(3);
    expectFrozenState(removed as AnnotationState);
    const undone = removed === null ? null : undoAnnotation(removed);
    expect(undone?.records.map((record) => record.id)).toEqual(["a", "b"]);
    expect(storedNumber(undone as AnnotationState, "b")).toBe(2);
    expect(removeAnnotation(state, "missing")).toBeNull();
    expect(removeAnnotation(state, "")).toBeNull();
    expect(state.records).toHaveLength(2);
    // A removal after an undo clears the redo that the undo created, so a
    // stale redo cannot re-apply the pre-removal list.
    const undoneAgain = undoAnnotation(state);
    expect(undoneAgain?.redo).toHaveLength(1);
    const removedAfterUndo = undoneAgain === null ? null : removeAnnotation(undoneAgain, "a");
    expect(removedAfterUndo?.records).toEqual([]);
    expect(removedAfterUndo?.redo).toEqual([]);
    expect(redoAnnotation(removedAfterUndo as AnnotationState)).toBeNull();
    expectFrozenState(removedAfterUndo as AnnotationState);
  });

  it("commits a batch of puts and removals as one history entry", () => {
    let state = createAnnotationState();
    state = put(state, "a", "1.2.3", 1);
    state = put(state, "b", "1.2.4", 2);
    const batch = putAnnotations(
      state,
      [
        { id: "c", frameOfReference: "1.2.3", tree: report(3) },
        { id: "a", frameOfReference: "1.2.3", tree: report(9) },
      ],
      ["b"],
    );
    expect(batch?.records.map((record) => record.id)).toEqual(["a", "c"]);
    expect(storedNumber(batch as AnnotationState, "a")).toBe(9);
    expect(batch?.undo).toHaveLength(3);
    expectFrozenState(batch as AnnotationState);
    const undone = batch === null ? null : undoAnnotation(batch);
    expect(undone?.records.map((record) => record.id)).toEqual(["a", "b"]);
    expect(storedNumber(undone as AnnotationState, "a")).toBe(1);
    // A batch put after an undo clears the redo that the undo created, so a
    // stale redo cannot re-apply the pre-batch list.
    const undoneBeforeBatch = undoAnnotation(state);
    expect(undoneBeforeBatch?.redo).toHaveLength(1);
    const batchAfterUndo = undoneBeforeBatch === null
      ? null
      : putAnnotations(undoneBeforeBatch, [{ id: "c", frameOfReference: "1.2.3", tree: report(3) }], []);
    expect(batchAfterUndo?.records.map((record) => record.id)).toEqual(["a", "c"]);
    expect(batchAfterUndo?.redo).toEqual([]);
    expect(redoAnnotation(batchAfterUndo as AnnotationState)).toBeNull();
    expectFrozenState(batchAfterUndo as AnnotationState);
  });

  it("refuses a whole batch without writing the state", () => {
    let state = createAnnotationState();
    state = put(state, "a", "1.2.3", 1);
    const records = state.records;
    const undoLength = state.undo.length;
    const refused: ContentItem = {
      relationship: "CONTAINS",
      valueType: "CONTAINER",
      concept: length,
      children: [],
    };
    expect(putAnnotations(state, [], [])).toBeNull();
    expect(putAnnotations(state, [{ id: "", frameOfReference: "1.2.3", tree: report(1) }], [])).toBeNull();
    expect(putAnnotations(state, [{ id: "b", frameOfReference: "", tree: report(1) }], [])).toBeNull();
    expect(putAnnotations(state, [{ id: "b", frameOfReference: "1.2.3", tree: refused }], [])).toBeNull();
    expect(putAnnotations(state, [], ["missing"])).toBeNull();
    expect(putAnnotations(state, [], [""])).toBeNull();
    // A valid put followed by a refused tree refuses the whole batch.
    expect(
      putAnnotations(
        state,
        [
          { id: "b", frameOfReference: "1.2.3", tree: report(2) },
          { id: "c", frameOfReference: "1.2.3", tree: refused },
        ],
        [],
      ),
    ).toBeNull();
    // A valid removal followed by an unknown id refuses the whole batch.
    expect(putAnnotations(state, [], ["a", "missing"])).toBeNull();
    // A valid put and a bad removal in one batch refuse the whole batch.
    expect(
      putAnnotations(state, [{ id: "b", frameOfReference: "1.2.3", tree: report(2) }], ["a", "missing"]),
    ).toBeNull();
    expect(state.records).toBe(records);
    expect(state.undo).toHaveLength(undoLength);
  });

  it("re-puts an id that a batch both removes and puts", () => {
    let state = createAnnotationState();
    state = put(state, "a", "1.2.3", 1);
    state = put(state, "b", "1.2.4", 2);
    const rePut = putAnnotations(
      state,
      [{ id: "a", frameOfReference: "1.2.3", tree: report(6) }],
      ["a"],
    );
    // An id in both lists is removed and put again at the end of the
    // insertion order, while a put of an id that is not removed replaces
    // it in place.
    expect(rePut?.records.map((record) => record.id)).toEqual(["b", "a"]);
    expect(storedNumber(rePut as AnnotationState, "a")).toBe(6);
    expect(rePut?.undo).toHaveLength(3);
  });

  it("refreshes records without touching undo or redo", () => {
    let state = createAnnotationState();
    state = put(state, "a", "1.2.3", 1);
    state = put(state, "b", "1.2.3", 2);
    const refreshed = refreshAnnotations(state, [
      { id: "a", frameOfReference: "1.2.3", tree: report(7) },
    ]);
    expect(refreshed?.undo).toHaveLength(2);
    expect(refreshed?.redo).toEqual([]);
    expectFrozenState(refreshed as AnnotationState);
    expect(storedNumber(refreshed as AnnotationState, "a")).toBe(7);
    const undone = refreshed === null ? null : undoAnnotation(refreshed);
    expect(undone?.records.map((record) => record.id)).toEqual(["a"]);
    expect(storedNumber(undone as AnnotationState, "a")).toBe(1);
    const undoneFirst = undoAnnotation(state);
    expect(undoneFirst).not.toBeNull();
    const refreshedAfterUndo = refreshAnnotations(undoneFirst as AnnotationState, [
      { id: "a", frameOfReference: "1.2.3", tree: report(8) },
    ]);
    expect(refreshedAfterUndo?.redo).toHaveLength(1);
    expect(redoAnnotation(refreshedAfterUndo as AnnotationState)).not.toBeNull();
    expectFrozenState(refreshedAfterUndo as AnnotationState);
    const refusedTree: ContentItem = {
      relationship: "CONTAINS",
      valueType: "CONTAINER",
      concept: length,
      children: [],
    };
    expect(refreshAnnotations(state, [])).toBeNull();
    expect(refreshAnnotations(state, [{ id: "missing", frameOfReference: "1.2.3", tree: report(1) }])).toBeNull();
    expect(refreshAnnotations(state, [{ id: "a", frameOfReference: "", tree: report(1) }])).toBeNull();
    expect(refreshAnnotations(state, [{ id: "a", frameOfReference: "1.2.3", tree: refusedTree }])).toBeNull();
    expect(storedNumber(state, "a")).toBe(1);
  });

  it("freezes stored records so a write is refused and undo still restores the original", () => {
    let state = createAnnotationState();
    state = ringPut(state, "a", "1.2.3", 4);
    const codedPut = putAnnotation(state, "b", "1.2.4", coded());
    expect(codedPut).not.toBeNull();
    state = codedPut as AnnotationState;
    const record = state.records[0];
    if (record === undefined) {
      throw new Error("fixture");
    }
    expect(() => {
      (record as { id: string }).id = "moved";
    }).toThrow();
    expect(() => {
      (record as { frameOfReference: string }).frameOfReference = "9.9.9";
    }).toThrow();
    // A content item's own field is frozen, here PS3.3 C.18.6.1.2's graphic.
    const group = record.tree.children[0];
    if (group === undefined || group.valueType !== "SCOORD") {
      throw new Error("fixture");
    }
    expect(() => {
      group.graphic = "POINT";
    }).toThrow();
    // The root's children array is frozen.
    expect(() => {
      (record.tree.children as ContentItem[]).push(coded());
    }).toThrow();
    // A CODE item's code is frozen.
    const codeRecord = state.records[1];
    if (codeRecord === undefined) {
      throw new Error("fixture");
    }
    const codeItem = codeRecord.tree.children[0];
    if (codeItem === undefined || codeItem.valueType !== "CODE") {
      throw new Error("fixture");
    }
    expect(() => {
      codeItem.code.meaning = "changed";
    }).toThrow();
    const points = group.points as number[][];
    const first = points[0];
    if (first === undefined) {
      throw new Error("fixture");
    }
    expect(() => {
      first[0] = 5;
    }).toThrow();
    expect(() => {
      points.push([9, 9]);
    }).toThrow();
    expect(() => {
      (group.concept as { meaning: string }).meaning = "changed";
    }).toThrow();
    expect(() => {
      (state.records as AnnotationRecord[]).push(record);
    }).toThrow();
    expect(() => {
      (state.undo as AnnotationRecord[][]).push([]);
    }).toThrow();
    expect(first).toEqual([1, 0]);
    const twice = undoAnnotation(undoAnnotation(state) as AnnotationState);
    expect(twice?.records).toEqual([]);
    const redone = redoAnnotation(twice as AnnotationState);
    const restored = redone?.records[0]?.tree.children[0];
    if (restored?.valueType !== "SCOORD") {
      throw new Error("fixture");
    }
    expect(restored.points[0]).toEqual([1, 0]);
  });

  it("freezes the batch and refresh routes so a history write is refused", () => {
    // A batch put is the Load marks route and a refresh is Save marks, so
    // both must freeze what they store. The record a batch put stored is
    // read back off a history entry, where a write would rewrite history.
    const batched = putAnnotations(
      createAnnotationState(),
      [{ id: "a", frameOfReference: "1.2.3", tree: report(1) }],
      [],
    );
    expect(batched).not.toBeNull();
    expectFrozenState(batched as AnnotationState);
    const state = put(batched as AnnotationState, "b", "1.2.3", 2);
    expectFrozenState(state);
    // undo[1] is the record list the put of b pushed, and it holds the
    // record the batch put stored.
    const batchRecord = state.undo[1]?.[0];
    if (batchRecord === undefined) {
      throw new Error("fixture");
    }
    expect(() => {
      (batchRecord.tree.children[0] as { number: number }).number = 999;
    }).toThrow();
    const undone = undoAnnotation(state);
    expect(storedNumber(undone as AnnotationState, "a")).toBe(1);
    const refreshed = refreshAnnotations(state, [
      { id: "a", frameOfReference: "1.2.3", tree: report(5) },
    ]);
    expect(refreshed).not.toBeNull();
    expectFrozenState(refreshed as AnnotationState);
    const refreshRecord = (refreshed as AnnotationState).records[0];
    if (refreshRecord === undefined) {
      throw new Error("fixture");
    }
    expect(() => {
      (refreshRecord.tree.children[0] as { number: number }).number = 999;
    }).toThrow();
    expect(storedNumber(refreshed as AnnotationState, "a")).toBe(5);
  });

  it("shares unchanged records and history entries by identity", () => {
    const s1 = put(createAnnotationState(), "a", "1.2.3", 1);
    const s2 = put(s1, "b", "1.2.4", 2);
    const s3 = put(s2, "c", "1.2.5", 3);
    const s4 = put(s3, "d", "1.2.6", 4);
    expect(s4.records[0]).toBe(s3.records[0]);
    expect(s4.records[0]).toBe(s1.records[0]);
    expect(s4.records[1]).toBe(s3.records[1]);
    expect(s4.records[1]).toBe(s2.records[1]);
    expect(s4.records[2]).toBe(s3.records[2]);
    expect(s4.undo[s4.undo.length - 1]).toBe(s3.records);
    expect(s4.undo[0]).toBe(s2.undo[0]);
    const undone = undoAnnotation(s4);
    expect(undone?.records).toBe(s3.records);
  });

  it("caps the history at 50 entries and drops the oldest", () => {
    expect(ANNOTATION_HISTORY_CAP).toBe(50);
    let state = createAnnotationState();
    for (let index = 0; index < ANNOTATION_HISTORY_CAP + 1; index += 1) {
      state = put(state, `r${index}`, `1.2.${index}`, index);
    }
    expect(state.undo).toHaveLength(ANNOTATION_HISTORY_CAP);
    // The 51st put is the trim branch of the cap, the steady state of any
    // session past 50 edits, so the state it returns must still be frozen.
    expectFrozenState(state);
    let walk = state;
    for (let index = 0; index < ANNOTATION_HISTORY_CAP; index += 1) {
      const next = undoAnnotation(walk);
      expect(next).not.toBeNull();
      walk = next as AnnotationState;
    }
    expect(walk.records.map((record) => record.id)).toEqual(["r0"]);
    expect(undoAnnotation(walk)).toBeNull();
  });

  it("caps the stacks that undo and redo grow", () => {
    let state = createAnnotationState();
    for (let index = 0; index < ANNOTATION_HISTORY_CAP + 1; index += 1) {
      state = put(state, `r${index}`, `1.2.${index}`, index);
    }
    let walked = state;
    for (let index = 0; index < ANNOTATION_HISTORY_CAP; index += 1) {
      walked = undoAnnotation(walked) as AnnotationState;
    }
    expect(walked.redo).toHaveLength(ANNOTATION_HISTORY_CAP);
    expectFrozenState(walked);
    let restored = walked;
    for (let index = 0; index < ANNOTATION_HISTORY_CAP; index += 1) {
      restored = redoAnnotation(restored) as AnnotationState;
    }
    expect(restored.undo).toHaveLength(ANNOTATION_HISTORY_CAP);
    expect(restored.records).toHaveLength(ANNOTATION_HISTORY_CAP + 1);
    expect(redoAnnotation(restored)).toBeNull();
    expectFrozenState(restored);
    const bloatedRedo: AnnotationState = {
      records: Object.freeze([]),
      undo: [Object.freeze([])],
      redo: Array.from({ length: ANNOTATION_HISTORY_CAP + 1 }, () => Object.freeze([])),
    };
    const undoneBloated = undoAnnotation(bloatedRedo);
    expect(undoneBloated?.redo).toHaveLength(ANNOTATION_HISTORY_CAP);
    expect(undoneBloated).not.toBeNull();
    expectFrozenState(undoneBloated as AnnotationState);
    const bloatedUndo: AnnotationState = {
      records: state.records,
      undo: Array.from({ length: ANNOTATION_HISTORY_CAP }, () => state.records),
      redo: [state.records, state.records],
    };
    const redoneBloated = redoAnnotation(bloatedUndo);
    expect(redoneBloated?.undo).toHaveLength(ANNOTATION_HISTORY_CAP);
    expect(redoneBloated).not.toBeNull();
    expectFrozenState(redoneBloated as AnnotationState);
  });

  it("holds the AC6 structural sharing bound over 50 snapshots of 4000-point rings", () => {
    // AC6, F-284. The measured bound is recorded beside the store: the
    // largest retained heap the harness sampled was 58,131,048 bytes and
    // the bound with the chosen margin is 120,000,000 bytes. This test pins
    // the sharing the bound stands on, one record object per put and one
    // shared list per history entry, which the pre-slice deep-copy store
    // fails at 555 reachable records.
    const IMAGES = 10;
    const SNAPSHOTS = 50;
    const POINTS = 4000;
    let state = createAnnotationState();
    for (let image = 0; image < IMAGES; image += 1) {
      state = ringPut(state, `image-${image}`, `2.25.${image}`, POINTS);
    }
    for (let snapshot = 0; snapshot < SNAPSHOTS; snapshot += 1) {
      const image = snapshot % IMAGES;
      const next = putAnnotation(state, `image-${image}`, `2.25.${image}`, ring(POINTS));
      expect(next).not.toBeNull();
      state = next as AnnotationState;
      expect(state.undo.length).toBeLessThanOrEqual(ANNOTATION_HISTORY_CAP);
    }
    expect(state.records).toHaveLength(IMAGES);
    expect(reachableRecords(state).size).toBe(IMAGES + SNAPSHOTS);
  });
});
