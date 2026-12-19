import { describe, expect, it } from "vitest";

import dcmjs from "dcmjs";

import type { ContentItem } from "./sr.js";
import { DOCUMENT_INPUT_MAX_BYTES } from "./document-codec.js";
import { readTid1500, readTid1500Groups, writeTid1500, type TidSource } from "./tid1500.js";

const concept: ContentItem["concept"] = {
  scheme: "SCT",
  value: "410668003",
  meaning: "Length",
};

const source: TidSource = {
  study: "1.2.3.4.5",
  series: "1.2.3.4.6",
  sopClass: "1.2.840.10008.5.1.4.1.1.2",
  sopInstance: "1.2.3.4.7",
};

function numItem(number: number, root: boolean): ContentItem & { valueType: "NUM" } {
  return {
    relationship: root ? null : "CONTAINS",
    valueType: "NUM",
    concept,
    number,
    unit: "mm",
    children: [],
  };
}

function textItem(label: string): ContentItem {
  return {
    relationship: "CONTAINS",
    valueType: "TEXT",
    concept: { scheme: "OCELLI", value: "operator", meaning: "Operator" },
    text: label,
    children: [],
  };
}

function container(childCount: number): ContentItem {
  const children: ContentItem[] = [numItem(12.5, false)];
  for (let index = 1; index < childCount; index += 1) {
    children.push({
      relationship: "CONTAINS",
      valueType: "TEXT",
      concept,
      text: String(index),
      children: [],
    });
  }
  return {
    relationship: null,
    valueType: "CONTAINER",
    concept,
    children,
  };
}

function latin1(bytes: Uint8Array): string {
  return new TextDecoder("latin1").decode(bytes);
}

const CHARSET_HEADER = [0x08, 0x00, 0x05, 0x00, 0x43, 0x53];

/** The file with its Specific Character Set element taken out. */
function withoutCharacterSet(bytes: Uint8Array): Uint8Array {
  let at = -1;
  for (let index = 132; index <= bytes.length - CHARSET_HEADER.length; index += 1) {
    if (CHARSET_HEADER.every((byte, offset) => bytes[index + offset] === byte)) {
      at = index;
      break;
    }
  }
  if (at < 0) {
    throw new Error("expected a character set");
  }
  const length = (bytes[at + 6] ?? 0) | ((bytes[at + 7] ?? 0) << 8);
  const out = new Uint8Array(bytes.length - 8 - length);
  out.set(bytes.subarray(0, at), 0);
  out.set(bytes.subarray(at + 8 + length), at);
  return out;
}

/** The file meta naming another writer's Implementation Class UID. */
function withImplementationClass(bytes: Uint8Array, uid: string): Uint8Array {
  const copy = new ArrayBuffer(bytes.byteLength);
  new Uint8Array(copy).set(bytes);
  const dict = dcmjs.data.DicomMessage.readFile(copy);
  const meta = dcmjs.data.DicomMetaDictionary.naturalizeDataset(dict.meta);
  meta.ImplementationClassUID = uid;
  const next = new dcmjs.data.DicomDict(dcmjs.data.DicomMetaDictionary.denaturalizeDataset(meta));
  next.dict = dict.dict;
  const view = next.write();
  return view instanceof Uint8Array ? view : new Uint8Array(view);
}

/** A NUM whose concept meaning holds a two-byte and a three-byte character. */
function lesionItem(): ContentItem & { valueType: "NUM" } {
  return {
    relationship: null,
    valueType: "NUM",
    concept: { scheme: "SCT", value: "410668003", meaning: "Lésion 肺" },
    number: 12.5,
    unit: "µg",
    children: [],
  };
}

describe("TID 1500", () => {
  it("reads 12.5 mm back with the same concept", () => {
    const root = numItem(12.5, true);
    const bytes = writeTid1500([root], source);
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const loaded = readTid1500(bytes);
    expect(loaded).not.toBeNull();
    const item = loaded?.[0];
    if (item === undefined || item.valueType !== "NUM") {
      throw new Error("expected a numeric root");
    }
    expect(item.number).toBe(12.5);
    expect(item.unit).toBe("mm");
    expect(item.concept).toEqual(concept);
    expect(item.relationship).toBeNull();
    expect(item.children).toEqual([]);
    expect(item).not.toBe(root);
    expect(root.number).toBe(12.5);
  });

  it("names template 1500 and the comprehensive 3D SR class", () => {
    const bytes = writeTid1500([numItem(1, true)], source);
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const text = latin1(bytes);
    expect(text.includes("1.2.840.10008.5.1.4.1.1.88.34")).toBe(true);
    expect(text.includes("1500")).toBe(true);
    const copy = new ArrayBuffer(bytes.byteLength);
    new Uint8Array(copy).set(bytes);
    const dict = dcmjs.data.DicomMessage.readFile(copy);
    const dataset = dcmjs.data.DicomMetaDictionary.naturalizeDataset(dict.dict);
    expect(dataset.ContentTemplateSequence).toMatchObject({ TemplateIdentifier: "1500" });
    expect(dataset.SOPClassUID).toBe("1.2.840.10008.5.1.4.1.1.88.34");
  });

  it("writes the required root Value Type the legacy writer omitted", () => {
    // PS3.3 C.17.2 makes Value Type (0040,A040) Type 1 at the document root.
    // dcmjs 0.52.2 omitted it; F-330 writes it, and dcmjs still reads the
    // bytes. This is the one deliberate writer semantic difference.
    const bytes = writeTid1500([numItem(2, true)], source);
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const copy = new ArrayBuffer(bytes.byteLength);
    new Uint8Array(copy).set(bytes);
    const dict = dcmjs.data.DicomMessage.readFile(copy);
    const dataset = dcmjs.data.DicomMetaDictionary.naturalizeDataset(dict.dict);
    expect(dataset.ValueType).toBe("CONTAINER");
    expect(readTid1500(bytes)).toHaveLength(1);
  });

  it("returns nothing for a refused tree, a root with no NUM, and an empty source", () => {
    const bad: ContentItem = {
      relationship: "CONTAINS",
      valueType: "NUM",
      concept,
      number: 1,
      unit: "mm",
      children: [],
    };
    const kept = numItem(4, true);
    expect(writeTid1500([kept, bad], source)).toBeNull();
    expect(kept.number).toBe(4);
    const noNumber: ContentItem = {
      relationship: null,
      valueType: "TEXT",
      concept,
      text: "note",
      children: [],
    };
    expect(writeTid1500([noNumber], source)).toBeNull();
    expect(writeTid1500([numItem(1, true)], { ...source, study: "" })).toBeNull();
    const two: ContentItem = {
      relationship: null,
      valueType: "CONTAINER",
      concept,
      children: [numItem(1, false), numItem(2, false)],
    };
    expect(writeTid1500([two], source)).toBeNull();
  });

  it("returns nothing for a null or undefined list instead of throwing", () => {
    expect(writeTid1500(null as unknown as ContentItem[], source)).toBeNull();
    expect(writeTid1500(undefined as unknown as ContentItem[], source)).toBeNull();
    expect(writeTid1500({} as unknown as ContentItem[], source)).toBeNull();
  });

  it("returns nothing for a detached buffer or view", () => {
    const buffer = new ArrayBuffer(8);
    structuredClone(buffer, { transfer: [buffer] });
    expect(readTid1500(buffer)).toBeNull();
    const view = new Uint8Array(new ArrayBuffer(8));
    structuredClone(view.buffer, { transfer: [view.buffer] });
    expect(readTid1500(view)).toBeNull();
    expect(readTid1500(-1 as unknown as ArrayBuffer)).toBeNull();
  });

  it("reads template 1499 as nothing", () => {
    const bytes = writeTid1500([numItem(3, true)], source);
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const copy = new ArrayBuffer(bytes.byteLength);
    new Uint8Array(copy).set(bytes);
    const dict = dcmjs.data.DicomMessage.readFile(copy);
    const dataset = dcmjs.data.DicomMetaDictionary.naturalizeDataset(dict.dict);
    const template = dataset.ContentTemplateSequence;
    if (template === null || typeof template !== "object" || !("TemplateIdentifier" in template)) {
      throw new Error("expected a template");
    }
    template.TemplateIdentifier = "1499";
    const rewritten = new dcmjs.data.DicomDict(dict.meta);
    rewritten.dict = dcmjs.data.DicomMetaDictionary.denaturalizeDataset(dataset);
    const produced = rewritten.write();
    const view = produced instanceof Uint8Array ? produced : new Uint8Array(produced);
    const verification = new ArrayBuffer(view.byteLength);
    new Uint8Array(verification).set(view);
    const mutated = dcmjs.data.DicomMessage.readFile(verification);
    expect(dcmjs.data.DicomMetaDictionary.naturalizeDataset(mutated.dict).ContentTemplateSequence)
      .toMatchObject({ TemplateIdentifier: "1499" });
    expect(readTid1500(view)).toBeNull();
  });

  it("refuses a document above the input bound before it crosses to Wasm", () => {
    const oversized = new Uint8Array(DOCUMENT_INPUT_MAX_BYTES + 1);
    expect(readTid1500(oversized)).toBeNull();
  });

  it("reads two measurements in caller order", () => {
    const first = numItem(1, true);
    const second = numItem(2, true);
    const bytes = writeTid1500([first, second], source);
    expect(bytes).not.toBeNull();
    const loaded = readTid1500(bytes ?? new Uint8Array());
    expect(loaded).toHaveLength(2);
    const left = loaded?.[0];
    const right = loaded?.[1];
    if (left === undefined || right === undefined || left.valueType !== "NUM" || right.valueType !== "NUM") {
      throw new Error("expected two numbers");
    }
    expect(left.number).toBe(1);
    expect(right.number).toBe(2);
    expect(left.unit).toBe("mm");
    expect(right.unit).toBe("mm");
  });

  it("stores an operator name and does not return it", () => {
    const root: ContentItem = {
      relationship: null,
      valueType: "CONTAINER",
      concept,
      children: [numItem(8, false), textItem("Ada")],
    };
    const bytes = writeTid1500([root], source);
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    expect(latin1(bytes).includes("Ada")).toBe(true);
    const loaded = readTid1500(bytes);
    expect(loaded).toHaveLength(1);
    const item = loaded?.[0];
    if (item === undefined || item.valueType !== "NUM") {
      throw new Error("expected the numeric root");
    }
    expect(item.number).toBe(8);
    expect(JSON.stringify(item).includes("Ada")).toBe(false);
  });

  it("reads the same measurement from two different documents", () => {
    const root = numItem(12.5, true);
    const first = writeTid1500([root], source);
    const second = writeTid1500([root], source);
    expect(first).not.toBeNull();
    expect(second).not.toBeNull();
    if (first === null || second === null) {
      throw new Error("expected two documents");
    }
    expect(latin1(first)).not.toBe(latin1(second));
    expect(readTid1500(first)).toEqual(readTid1500(second));
  });

  it("refuses 4000 nodes and writes 3999", () => {
    expect(writeTid1500([container(3999)], source)).toBeNull();
    const bytes = writeTid1500([container(3998)], source);
    expect(bytes).not.toBeNull();
    const loaded = readTid1500(bytes ?? new Uint8Array());
    expect(loaded).toHaveLength(1);
  });

  it("declares ISO_IR 192 for a non-ASCII basic report and both readers take it", () => {
    // PS3.3 C.12.1.1.2: ISO_IR 192 is UTF-8 for every string of the data set,
    // sequence items included. "é" is C3 A9 and "肺" is E8 82 BA.
    const root = lesionItem();
    const bytes = writeTid1500([root], source);
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    expect(latin1(bytes).includes("ISO_IR 192")).toBe(true);
    const loaded = readTid1500(bytes);
    expect(loaded?.[0]?.concept).toEqual(root.concept);
    const item = loaded?.[0];
    if (item === undefined || item.valueType !== "NUM") {
      throw new Error("expected a numeric root");
    }
    expect(item.unit).toBe("µg");
    const groups = readTid1500Groups(bytes);
    expect(groups?.unread).toBe(0);
    const group = groups?.groups[0];
    const child = group?.children[0];
    if (child === undefined || child.valueType !== "NUM") {
      throw new Error("expected the group's NUM");
    }
    expect(child.concept).toEqual(root.concept);
    expect(child.unit).toBe("µg");
  });

  it("keeps ASCII basic output without a declared set", () => {
    // The legacy acceptance lane compares the shape of an ASCII report, so
    // the writer adds the element only when a value needs it.
    const bytes = writeTid1500([numItem(12.5, true)], source);
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    expect(latin1(bytes).includes("ISO_IR 192")).toBe(false);
    const loaded = readTid1500(bytes);
    const item = loaded?.[0];
    if (item === undefined || item.valueType !== "NUM") {
      throw new Error("expected a numeric root");
    }
    expect(item.unit).toBe("mm");
    expect(readTid1500Groups(bytes)?.unread).toBe(0);
  });

  it("reads an old Ocelli basic report whose UTF-8 had no declared set", () => {
    // Every basic report this package wrote before the writer named a set
    // holds UTF-8, and its file meta still names Ocelli.
    const root = lesionItem();
    const bytes = writeTid1500([root], source);
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const legacy = withoutCharacterSet(bytes);
    const loaded = readTid1500(legacy);
    expect(loaded?.[0]?.concept).toEqual(root.concept);
    const item = loaded?.[0];
    if (item === undefined || item.valueType !== "NUM") {
      throw new Error("expected a numeric root");
    }
    expect(item.unit).toBe("µg");
    const groups = readTid1500Groups(legacy);
    expect(groups?.unread).toBe(0);
    const child = groups?.groups[0]?.children[0];
    if (child === undefined || child.valueType !== "NUM") {
      throw new Error("expected the group's NUM");
    }
    expect(child.concept).toEqual(root.concept);
  });

  it("does not read an undeclared set from another writer as UTF-8", () => {
    // Without Ocelli's Implementation Class UID the file is not identifiable
    // as this package's own output, so the grouped reader keeps the default
    // repertoire and counts the group unread rather than showing it wrong.
    const bytes = writeTid1500([lesionItem()], source);
    expect(bytes).not.toBeNull();
    if (bytes === null) {
      throw new Error("expected bytes");
    }
    const foreign = withoutCharacterSet(withImplementationClass(bytes, "1.2.826.0.1.3680043.8.498.1"));
    expect(readTid1500(foreign)?.[0]?.concept.meaning).not.toBe("Lésion 肺");
    const groups = readTid1500Groups(foreign);
    expect(groups?.unread).toBe(1);
    expect(groups?.groups).toEqual([]);
  });
});
