import { isDeepStrictEqual } from "node:util";

export const headerCompareInvocation = "compare/default";
export const headerCompareProviderScope = "header-compare-ui";
export const headerCompareCases = {
  "headers-compare": { name: "local-held-files-compare", control: 'viewer-select:has(#compare-b) button[role="combobox"]' },
  "headers-explicit-copy": { name: "local-explicit-copy", control: "#copy-comparison" },
};

const files = ["pair/a.dcm", "pair/b.dcm"];
const center = ["(0028,1050)", "WindowCenter", "changed", "DS", "40", "DS", "60"];
const sha256 = /^[a-f0-9]{64}$/u;
// The F-310 amendment's held route for the first pair. Both prior ids
// answer 410 at `/compare-hold`, both files are posted again under the
// compare's own hold, and one compare names the new pair and answers 200.
// The pre-F-310 shape, two compares with the second a retry after a 410,
// is not this route and is refused.
const heldAgain = { count: 1, changedA: true, changedB: true, gone: [410, 410], oneHold: true };

export function isHeaderCompareCase(workflow, item, control) {
  const known = headerCompareCases[workflow];
  return Boolean(known && item.invocation === headerCompareInvocation &&
    item.source === "local" && item.case === known.name && control === known.control);
}

// The standing browser observer first validates its full joint packet.
// Keep each inventory witness tied to the actual action it describes.
export function compactHeaderCompareWitness(workflow, witness) {
  if (workflow === "headers-compare") {
    const { detailsOpen, headerCount, paintedCount, files, changedCenter, requests } = witness;
    return { detailsOpen, headerCount, paintedCount, files, changedCenter, requests };
  }
  if (workflow === "headers-explicit-copy") {
    return { files: witness.files, clipboard: witness.clipboard };
  }
  throw new Error("unknown header comparison action");
}

export function isHeaderCompareWitness(workflow, witness) {
  if (!isDeepStrictEqual(witness?.files, files)) return false;
  if (workflow === "headers-compare") {
    return Number.isSafeInteger(witness.headerCount) && witness.headerCount > 0 &&
      isDeepStrictEqual(witness, {
        files, detailsOpen: true, headerCount: witness.headerCount, paintedCount: 34,
        changedCenter: center, requests: heldAgain,
      });
  }
  if (workflow === "headers-explicit-copy") {
    const digest = witness.clipboard?.sha256;
    return sha256.test(digest ?? "") && isDeepStrictEqual(witness, {
      files, clipboard: { precedingWrites: 3, writes: 4, lines: 35, fourFields: true,
        header: "path\tresult\tA pair/a.dcm\tB pair/b.dcm", sha256: digest, expectedSha256: digest },
    });
  }
  return false;
}
