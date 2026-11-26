/**
 * Annotation records indexed by frame of reference, with an undo history.
 *
 * Decision D13 says each record holds the F-094 content tree. The HLD does
 * not define an undo stack. The local rules are in
 * `.claude/plans/F-095-design.md`. This module does not measure and it does
 * not edit the drawing layer.
 *
 * F-284 slice A1 makes the store structural. The caller's contract, which
 * the store does not check, is one record per image whose tree is a
 * container of one group per mark. Every stored record and every record
 * list is frozen, so neither a put nor a direct write can change history.
 * A put copies only the record it names and shares every other record and
 * every earlier history entry by identity.
 *
 * AC6 bound, measured on this store with `node --expose-gc` over the
 * `.claude/scratch/ac6-harness.mjs` workload, 10 image records seeded with
 * 4000-point POLYLINE rings and then 50 snapshot puts cycling them, on node
 * v24.13.0, 2026-11-24. The harness samples `heapUsed` after `gc()` at each
 * put, so the figure is the largest retained heap, 58,131,048 bytes, the
 * largest of four runs, between 44,529,616 and 45,023,792 bytes above the
 * post-seed baseline, against 895,823,576 bytes for the pre-slice deep-copy
 * store, with 60 distinct record objects reachable against 555. The chosen
 * margin is twice that figure, rounded up, so the bound is 120,000,000
 * bytes of retained heap for this workload. `annotation-state.test.ts` pins the
 * invariants the bound stands on: one record object per put, one shared
 * list per history entry, no copy of any unchanged record.
 */

import { contentTree, type ContentItem } from "./sr.js";

export type AnnotationRecord = {
  readonly id: string;
  readonly frameOfReference: string;
  readonly tree: ContentItem;
};

export type AnnotationState = {
  readonly records: readonly AnnotationRecord[];
  readonly undo: readonly (readonly AnnotationRecord[])[];
  readonly redo: readonly (readonly AnnotationRecord[])[];
};

/**
 * The most entries the undo history holds. A push past the cap drops the
 * oldest entry, F-263 ruling N13, matching the reference's HistoryMemo.
 */
export const ANNOTATION_HISTORY_CAP = 50;

const NO_RECORDS: readonly AnnotationRecord[] = Object.freeze([]);
const NO_STEPS: readonly (readonly AnnotationRecord[])[] = Object.freeze([]);

function freezeTree(item: ContentItem): void {
  Object.freeze(item);
  Object.freeze(item.concept);
  Object.freeze(item.children);
  for (const child of item.children) {
    freezeTree(child);
  }
  if (item.valueType === "CODE") {
    Object.freeze(item.code);
  }
  if (item.valueType === "SCOORD" || item.valueType === "SCOORD3D") {
    Object.freeze(item.points);
    for (const point of item.points) {
      Object.freeze(point);
    }
  }
}

/** Freeze one record and its whole tree. The tree is this module's own copy. */
function freezeRecord(record: AnnotationRecord): AnnotationRecord {
  freezeTree(record.tree);
  return Object.freeze(record);
}

function freezeList(records: readonly AnnotationRecord[]): readonly AnnotationRecord[] {
  return Object.freeze(records.slice());
}

function freezeSteps(
  steps: readonly (readonly AnnotationRecord[])[],
): readonly (readonly AnnotationRecord[])[] {
  return Object.freeze(steps.slice());
}

/** Drop the oldest entries past the cap, on every push. */
function capSteps(
  steps: readonly (readonly AnnotationRecord[])[],
): readonly (readonly AnnotationRecord[])[] {
  if (steps.length <= ANNOTATION_HISTORY_CAP) {
    return steps;
  }
  return freezeSteps(steps.slice(steps.length - ANNOTATION_HISTORY_CAP));
}

/** The history after one commit: the prior list as one shared entry, capped. */
function pushHistory(state: AnnotationState): readonly (readonly AnnotationRecord[])[] {
  return capSteps(freezeSteps(state.undo.concat([state.records])));
}

/** An empty record list and two empty stacks. */
export function createAnnotationState(): AnnotationState {
  return { records: NO_RECORDS, undo: NO_STEPS, redo: NO_STEPS };
}

function copyRecord(record: AnnotationRecord): AnnotationRecord | null {
  const tree = contentTree(record.tree);
  if (tree === null) {
    return null;
  }
  return {
    id: record.id,
    frameOfReference: record.frameOfReference,
    tree,
  };
}

/**
 * Append one record, or replace the same id.
 * A blank id, a blank UID, or a tree `contentTree` refuses returns nothing
 * and does not write `state`. Unchanged records and earlier history entries
 * are shared by identity, so one put copies one tree.
 */
export function putAnnotation(
  state: AnnotationState,
  id: string,
  frameOfReference: string,
  tree: ContentItem,
): AnnotationState | null {
  if (id.length === 0 || frameOfReference.length === 0) {
    return null;
  }
  const copiedTree = contentTree(tree);
  if (copiedTree === null) {
    return null;
  }
  const next = freezeRecord({ id, frameOfReference, tree: copiedTree });
  const records = state.records.slice();
  const index = records.findIndex((record) => record.id === id);
  if (index >= 0) {
    records[index] = next;
  } else {
    records.push(next);
  }
  return { records: freezeList(records), undo: pushHistory(state), redo: NO_STEPS };
}

/**
 * Commit several record puts and record removals as one history entry, for
 * a Load marks that empties one image while it fills another. The removals
 * are applied first, then the puts, so an id in both lists is removed and
 * put again at the end of the insertion order, while a put of an id that
 * is not removed replaces it in place.
 * Every put tree is validated and every removal id must name a record
 * before anything is written. An empty batch, a blank id, a blank UID, a
 * refused tree, or a removal with no record refuses the whole batch.
 */
export function putAnnotations(
  state: AnnotationState,
  puts: readonly AnnotationRecord[],
  removedIds: readonly string[],
): AnnotationState | null {
  if (puts.length === 0 && removedIds.length === 0) {
    return null;
  }
  const removals = new Set<string>();
  for (const id of removedIds) {
    if (id.length === 0 || !state.records.some((record) => record.id === id)) {
      return null;
    }
    removals.add(id);
  }
  const stored = new Map<string, AnnotationRecord>();
  for (const put of puts) {
    if (put.id.length === 0 || put.frameOfReference.length === 0) {
      return null;
    }
    const copiedTree = contentTree(put.tree);
    if (copiedTree === null) {
      return null;
    }
    stored.set(
      put.id,
      freezeRecord({ id: put.id, frameOfReference: put.frameOfReference, tree: copiedTree }),
    );
  }
  const records = state.records.filter((record) => !removals.has(record.id));
  for (const [id, record] of stored) {
    const index = records.findIndex((item) => item.id === id);
    if (index >= 0) {
      records[index] = record;
    } else {
      records.push(record);
    }
  }
  return { records: freezeList(records), undo: pushHistory(state), redo: NO_STEPS };
}

/**
 * Drop the record named by `id`, one history entry, for an image whose last
 * mark goes. A blank id or an id with no record refuses.
 */
export function removeAnnotation(state: AnnotationState, id: string): AnnotationState | null {
  if (id.length === 0) {
    return null;
  }
  const index = state.records.findIndex((record) => record.id === id);
  if (index < 0) {
    return null;
  }
  const records = state.records.slice();
  records.splice(index, 1);
  return { records: freezeList(records), undo: pushHistory(state), redo: NO_STEPS };
}

/**
 * Replace the named records by id through the same `contentTree` validation
 * and leave `undo` and `redo` untouched, for Save marks' non-history
 * refresh. An empty list, a blank id, a blank UID, a refused tree, or an id
 * with no record refuses and writes nothing.
 */
export function refreshAnnotations(
  state: AnnotationState,
  puts: readonly AnnotationRecord[],
): AnnotationState | null {
  if (puts.length === 0) {
    return null;
  }
  const stored = new Map<string, AnnotationRecord>();
  for (const put of puts) {
    if (put.id.length === 0 || put.frameOfReference.length === 0) {
      return null;
    }
    const copiedTree = contentTree(put.tree);
    if (copiedTree === null) {
      return null;
    }
    stored.set(
      put.id,
      freezeRecord({ id: put.id, frameOfReference: put.frameOfReference, tree: copiedTree }),
    );
  }
  const records = state.records.slice();
  for (const [id, record] of stored) {
    const index = records.findIndex((item) => item.id === id);
    if (index < 0) {
      return null;
    }
    records[index] = record;
  }
  return { records: freezeList(records), undo: state.undo, redo: state.redo };
}

/** Records whose UID is exactly `frameOfReference`, in insertion order. */
export function annotationsForFrame(
  state: AnnotationState,
  frameOfReference: string,
): readonly AnnotationRecord[] | null {
  const found: AnnotationRecord[] = [];
  for (const record of state.records) {
    if (record.frameOfReference !== frameOfReference) {
      continue;
    }
    const copied = copyRecord(record);
    if (copied === null) {
      return null;
    }
    found.push(copied);
  }
  return found;
}

/** The record list from before the latest history entry. */
export function undoAnnotation(state: AnnotationState): AnnotationState | null {
  const prior = state.undo[state.undo.length - 1];
  if (prior === undefined) {
    return null;
  }
  return {
    records: prior,
    undo: freezeSteps(state.undo.slice(0, -1)),
    redo: capSteps(freezeSteps(state.redo.concat([state.records]))),
  };
}

/** The record list that the latest undo left. */
export function redoAnnotation(state: AnnotationState): AnnotationState | null {
  const next = state.redo[state.redo.length - 1];
  if (next === undefined) {
    return null;
  }
  return {
    records: next,
    undo: capSteps(freezeSteps(state.undo.concat([state.records]))),
    redo: freezeSteps(state.redo.slice(0, -1)),
  };
}
