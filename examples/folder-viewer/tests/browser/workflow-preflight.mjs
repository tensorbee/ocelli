// Static catalogue prerequisites. Physical, provider and reference results
// are verified independently after the named browser and oracle runs.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { posix } from "node:path";
import { fileURLToPath } from "node:url";
import { JSDOM } from "jsdom";
import ts from "typescript";
import { extractRenderedWorkflows, validateRenderedWorkflows } from "./rendered-workflows.mjs";
import { nativeVideoInvocation, nativeVideoProfile } from "./native-video-case-receipts.mjs";
import { validateCatalogueDeclarations } from "./workflow-coverage.mjs";

const repo = fileURLToPath(new URL("../../../../", import.meta.url));
const browser = "examples/folder-viewer/tests/browser/";
const git = (...args) => execFileSync("git", args, { cwd: repo, maxBuffer: 24 * 1024 * 1024 });
const stagedPaths = () => new Set(git("ls-files", "-z").toString().split("\0"));
const staged = path => git("show", `:${path}`).toString();
const listed = (paths, path) => {
  assert.ok(paths.has(path), `catalogue preflight needs staged ${path}`);
  return staged(path);
};
const appOrigin = "https://inventory.invalid";
function moduleAnchors(path, contents) {
  const imports = [];
  const literals = new Set();
  const source = ts.createSourceFile(path, contents, ts.ScriptTarget.Latest, true);
  function visit(node) {
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) {
      literals.add(node.text);
      const parent = node.parent;
      if ((ts.isImportDeclaration(parent) || ts.isExportDeclaration(parent)) && parent.moduleSpecifier === node ||
        ts.isCallExpression(parent) && parent.expression.kind === ts.SyntaxKind.ImportKeyword) {
        const child = posix.normalize(posix.join(posix.dirname(path), node.text));
        if (/^\.\.?\//u.test(node.text) && child.startsWith(browser) &&
          child.endsWith(".mjs") && !child.endsWith(".test.mjs")) imports.push(child);
      }
    }
    ts.forEachChild(node, visit);
  }
  source.forEachChild(visit);
  return { imports, literals };
}

function moduleBindings(entry, readModule, cache) {
  const visited = new Set();
  const literals = new Set();
  const pending = [entry];
  while (pending.length) {
    const path = pending.pop();
    if (visited.has(path)) continue;
    visited.add(path);
    if (!cache.has(path)) cache.set(path, moduleAnchors(path, readModule(path)));
    const bound = cache.get(path);
    pending.push(...bound.imports);
    for (const literal of bound.literals) literals.add(literal);
  }
  return literals;
}

export function stagedMoreRows(document) {
  const dom = extractRenderedWorkflows(document);
  return validateRenderedWorkflows(dom, [...new Set(dom.rows.map(row => row.moreRow))]);
}

export function stagedCaseAuthority(images, readModule) {
  const modules = new Map();
  const entries = new Map();
  return (row, item, invocation, selector = row.control) => {
    if (!entries.has(invocation.script)) entries.set(invocation.script, moduleBindings(invocation.script, readModule, modules));
    const bindings = entries.get(invocation.script);
    const key = row.workflow;
    const controls = [...images.querySelectorAll(selector)];
    assert.ok(controls.some(control => !control.closest("template")) || bindings.has(selector),
      `${key}: Images selector is absent from the staged page and registered producer`);
    assert.ok(bindings.has(item.case), `${key}: named case is absent from its staged registered producer`);
  };
}

export function runCataloguePreflight(profile = "portable") {
  git("diff", "--quiet", "--");
  const tree = git("write-tree").toString().trim();
  const paths = stagedPaths();
  const json = path => JSON.parse(listed(paths, path));
  const catalogue = json(browser + "workflows.json");
  const scopePolicy = json(browser + "scope-policy.json");
  const allocation = json("docs/sprints/allocation.json");
  const backlog = listed(paths, "docs/sprints/BACKLOG.md");
  const currentSprint = listed(paths, "docs/sprints/CURRENT_SPRINT.md");
  const commands = selected => JSON.parse(execFileSync(process.env.OCELLI_PYTHON || "python3",
    ["-B", browser + "workflow-commands.py", repo, "--profile", selected], { cwd: repo }));
  const invocations = commands(profile);
  const nativeDeclaration = profile !== nativeVideoProfile
    ? commands(nativeVideoProfile).find(row => row.invocation === nativeVideoInvocation) : undefined;
  const more = new JSDOM(listed(paths, "examples/folder-viewer/src/more.html"), { url: appOrigin + "/more" });
  const images = new JSDOM(listed(paths, "examples/folder-viewer/src/page.html"), { url: appOrigin + "/" });
  try {
    const rendered = stagedMoreRows(more.window.document);
    validateCatalogueDeclarations({ expectedTree: tree, tree, workflows: catalogue.workflows,
      referenceProfiles: catalogue.referenceProfiles, allocation, backlog, currentSprint, scopePolicy, invocations, profile, nativeDeclaration,
      renderedRows: rendered },
    stagedCaseAuthority(images.window.document, path => listed(paths, path)));
    git("diff", "--quiet", "--");
    assert.equal(git("write-tree").toString().trim(), tree, "staged tree changed during catalogue preflight");
    return { tree, workflows: rendered.length, invocations: invocations.length, evidence: "unverified" };
  } finally {
    more.window.close();
    images.window.close();
  }
}
