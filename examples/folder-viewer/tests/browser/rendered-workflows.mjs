// Proposed F-262 browser adapter for the visible private catalogue fields.
// A rendered row may contain several independently evidenced actions.
import assert from "node:assert/strict";
import { viewerTool } from "./viewer-tool.mjs";

export function extractRenderedWorkflows(stagedDocument) {
  const dom = stagedDocument ?? document;
  const outside = [];
  const rows = [];
  const keys = [];
  const visible = element => stagedDocument ? Boolean(element && !element.closest("[hidden], [aria-hidden=true], template"))
    : Boolean(element?.checkVisibility({
    checkOpacity: true, checkVisibilityCSS: true,
  }) && element.getClientRects().length);
  const oneVisible = (container, selector) => {
    const elements = [...container.querySelectorAll(selector)];
    return elements.length === 1 && visible(elements[0]) ? elements[0] : null;
  };
  const field = (container, selector) => oneVisible(container, selector)?.textContent.trim() || "";
  for (const row of dom.querySelectorAll("main tr[data-workflow]")) {
    if (!visible(row)) continue;
    keys.push(row.dataset.workflow);
    for (const leaf of row.querySelectorAll("[data-workflow-leaf]")) {
      if (!visible(leaf) || leaf.closest("tr") !== row) continue;
      const link = oneVisible(leaf, "a[data-images-link]");
      const destination = link && new URL(link.href);
      const evidence = oneVisible(leaf, "[data-reference-method]");
      rows.push({
        workflow: leaf.dataset.workflowLeaf,
        moreRow: row.dataset.workflow,
        delivery: leaf.dataset.delivery,
        label: field(leaf, "[data-workflow-name]"),
        deliveryLabel: field(leaf, "[data-delivery-label]"),
        reason: field(leaf, "[data-workflow-reason]"),
        owner: field(leaf, "[data-workflow-owner]"),
        sources: [...leaf.querySelectorAll("[data-workflow-source]")].filter(visible).map(source => ({
          mode: source.dataset.workflowSource,
          label: source.textContent.trim(),
        })),
        images: Boolean(visible(link) && destination?.origin === dom.location.origin
          && destination.pathname === "/" && link.textContent.trim()),
        tiers: [...leaf.querySelectorAll("[data-workflow-tier]")].filter(visible).map(tier => ({
          tier: tier.dataset.workflowTier,
          state: tier.dataset.state,
          label: field(tier, "[data-tier-label]"),
          reason: field(tier, "[data-tier-reason]"),
          refusal: field(tier, "[data-tier-refusal]"),
          evidenceMode: field(tier, "[data-tier-mode]"),
        })),
        reference: visible(evidence) ? {
          method: evidence.dataset.referenceMethod,
          label: field(evidence, "[data-reference-label]"),
          version: field(evidence, "[data-reference-version]"),
          claim: field(evidence, "[data-reference-claim]"),
          reason: field(evidence, "[data-reference-reason]"),
          locator: field(evidence, "[data-reference-locator]"),
        } : null,
      });
    }
  }
  for (const leaf of dom.querySelectorAll("main [data-workflow-leaf]")) {
    if (visible(leaf) && !leaf.closest("tr[data-workflow]")) outside.push(leaf.dataset.workflowLeaf);
  }
  return { keys, rows, outside };
}

const deliveryLabels = {
  available: "Available", partial: "Partial", planned: "Planned", deferred: "Deferred",
};

const referenceLabels = {
  measured: "Measured", "source-inspected": "Source inspected",
  "beyond-reference": "Beyond reference", unverified: "Unverified",
};

const sourceLabels = { local: "Local", dicomweb: "DICOMweb", generated: "Generated" };

const tierStateLabels = {
  available: "Available", degraded: "Degraded", unavailable: "Unavailable",
  "not-applicable": "Not applicable", unmeasured: "Unmeasured",
};
const tierModeLabels = new Map([["Ordinary", "ordinary"], ["Forced refusal", "forced-refusal"]]);

function renderTierMap(row) {
  assert.equal(row.tiers.length, 3, `${row.workflow} needs three visible tier dispositions`);
  const tiers = new Map();
  for (const tier of row.tiers) {
    assert.ok(["A", "B", "C"].includes(tier.tier) && !tiers.has(tier.tier),
      `${row.workflow} has an invalid or duplicate tier ${tier.tier}`);
    assert.ok(Object.hasOwn(tierStateLabels, tier.state) && tierStateLabels[tier.state] === tier.label,
      `${row.workflow} has no matching visible tier ${tier.tier} disposition`);
    if (tier.evidenceMode) assert.ok(tierModeLabels.has(tier.evidenceMode),
      `${row.workflow} has an unknown tier ${tier.tier} evidence mode`);
    if (["unmeasured", "not-applicable"].includes(tier.state)) {
      assert.ok(tier.reason && !tier.refusal && !tier.evidenceMode,
        `${row.workflow} has an incomplete or misleading tier ${tier.tier} disposition`);
    }
    if (tier.state === "unavailable") {
      assert.ok(tier.reason && tier.refusal && tierModeLabels.has(tier.evidenceMode),
        `${row.workflow} has no visible named tier ${tier.tier} refusal and evidence mode`);
    } else {
      assert.ok(!tier.refusal && !tier.evidenceMode, `${row.workflow} has a refusal on non-refused tier ${tier.tier}`);
    }
    if (tier.state === "degraded") assert.ok(tier.reason, `${row.workflow} has no visible degraded tier ${tier.tier} reason`);
    tiers.set(tier.tier, {
      state: tier.state, reason: tier.reason || undefined, refusal: tier.refusal || undefined,
      evidenceMode: tierModeLabels.get(tier.evidenceMode),
    });
  }
  return Object.fromEntries(tiers);
}

export function validateRenderedWorkflows(dom, scopedRows = dom.keys) {
  assert.deepEqual(dom.outside, [], "workflow leaf is outside its More row");
  assert.ok(dom.keys.length > 0 && dom.rows.length > 0, "the More table has no visible workflow leaves");
  assert.equal(new Set(dom.keys).size, dom.keys.length, "More row keys must be unique");
  for (const key of scopedRows) {
    assert.ok(key && dom.keys.includes(key) && dom.rows.some(row => row.moreRow === key),
      `More row ${key} has no visible leaf`);
  }
  const seen = new Set();
  const rows = dom.rows.map(row => {
    assert.ok(row.workflow && row.label && dom.keys.includes(row.moreRow) && !seen.has(row.workflow), `invalid visible workflow ${row.workflow}`);
    seen.add(row.workflow);
    assert.ok(Object.hasOwn(deliveryLabels, row.delivery) && row.deliveryLabel === deliveryLabels[row.delivery],
      `${row.workflow} has no matching visible delivery label`);
    assert.ok(Object.hasOwn(referenceLabels, row.reference?.method)
      && row.reference.label === referenceLabels[row.reference.method] && row.reference.version && row.reference.claim,
      `${row.workflow} is missing its visible reference method, build, or claim`);
    if (row.reference.method === "unverified") {
      assert.ok(row.reference.reason && !row.reference.locator, `${row.workflow} has no unverified reference reason or has a measured locator`);
    } else {
      assert.ok(row.reference.locator, `${row.workflow} has no visible reference evidence locator`);
    }
    const sources = row.sources.map(source => {
      assert.ok(Object.hasOwn(sourceLabels, source.mode) && source.label === sourceLabels[source.mode],
        `${row.workflow} has an unknown visible source mode`);
      return source.mode;
    });
    assert.equal(new Set(sources).size, sources.length, `${row.workflow} has duplicate visible source modes`);
    if (row.delivery === "available" || row.delivery === "partial") {
      assert.ok(row.images, `${row.workflow} has no visible Images link`);
      assert.ok(sources.length, `${row.workflow} has no visible admitted source`);
    } else {
      assert.ok(row.owner && row.reason, `${row.workflow} has no visible roadmap owner or reason`);
      assert.ok(!row.images && sources.length === 0, `${row.workflow} has a visible action or admitted source before delivery`);
    }
    return {
      workflow: row.workflow,
      moreRow: row.moreRow,
      delivery: row.delivery,
      reason: row.reason || undefined,
      owner: row.owner || undefined,
      sources,
      tiers: renderTierMap(row),
      reference: { method: row.reference.method, version: row.reference.version,
        claim: row.reference.claim, reason: row.reference.reason || undefined,
        locator: row.reference.locator || undefined },
    };
  });
  return rows.filter(row => scopedRows.includes(row.moreRow));
}

export async function collectMoreWorkflowRows(page, viewerUrl, scopedRows) {
  const url = new URL("/more", viewerUrl);
  const response = await page.goto(url.href);
  assert.equal(response?.status(), 200, "release viewer did not serve More");
  assert.equal(page.url(), url.href, "the More request did not stay on the release viewer");
  for (const section of await page.locator("main details[data-workflow-details]").all()) {
    if (!await section.evaluate(node => node.open)) {
      await section.locator("summary").click();
    }
  }
  const dom = await page.evaluate(extractRenderedWorkflows);
  return validateRenderedWorkflows(dom, scopedRows ?? [...new Set(dom.rows.map(row => row.moreRow))]);
}

// Call inside an existing case after the actual source/target are established.
// This proof is only the user-facing entry, not the case's settled result.
export async function observeImagesControl(page, viewerUrl, scope, selector) {
  const origin = new URL(viewerUrl).origin;
  const location = new URL(page.url());
  assert.equal(location.origin, origin, "action does not belong to the built viewer");
  assert.equal(location.pathname, "/", "action is not mounted on Images");
  const control = scope.locator(selector);
  assert.equal(await control.count(), 1, `ambiguous Images control ${selector}`);
  await viewerTool(control);
  assert.ok(await control.isVisible(), `hidden Images control ${selector}`);
  assert.ok(await control.isEnabled(), `disabled Images control ${selector}`);
  return { selector, visible: true, enabled: true };
}
