// F-294. Both paths read the README installed from the core tarball.
// The package gate runs --check without Playwright or a browser.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, mkdirSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { basename, extname, join } from "node:path";
import { fileURLToPath } from "node:url";

import ts from "typescript";

const root = fileURLToPath(new URL("../../..", import.meta.url));
const packages = ["core", "react", "wasm"];
const files = [
  ["index.html", "html"],
  ["main.js", "js"],
  ["ocelli-worker.js", "js"],
  ["qido.js", "js"],
];
const publicImports = new Set(["@ocelli/core", "@ocelli/wasm"]);
const portHost = "127.0.0.1";

function rejectDynamicImports(node, filename) {
  if (ts.isCallExpression(node)) {
    assert(node.expression.kind !== ts.SyntaxKind.ImportKeyword,
      `Dynamic import in ${filename}. Use a static import from a public package entry.`);
  }
  ts.forEachChild(node, (child) => rejectDynamicImports(child, filename));
}

function prepareExamples(consumer) {
  const readme = readFileSync(join(consumer, "node_modules/@ocelli/core/README.md"), "utf8");
  const app = join(consumer, "readme-app");
  mkdirSync(app, { recursive: true });
  for (const [filename, language] of files) {
    const sections = readme.split(`<!-- example: ${filename} -->`);
    assert.equal(sections.length, 2, `Packed core README must contain one example marker for ${filename}`);
    const fenced = /^\s*```(html|js)[ \t]*\r?\n([\s\S]*?)\r?\n```[ \t]*(?:\r?\n|$)/u.exec(sections[1]);
    assert(fenced?.[1] === language, `Packed core README example for ${filename} must be a ${language} fence`);
    const code = fenced[2];
    const sample = join(app, filename);
    writeFileSync(sample, code);
    if (language !== "js") continue;
    execFileSync(process.execPath, ["--check", sample], { stdio: "inherit" });

    const parsed = ts.createSourceFile(filename, code, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
    rejectDynamicImports(parsed, filename);
    const declarations = parsed.statements.filter((statement) =>
      ts.isImportDeclaration(statement)
      || (ts.isExportDeclaration(statement) && statement.moduleSpecifier !== undefined),
    );
    for (const declaration of declarations) {
      assert(ts.isStringLiteral(declaration.moduleSpecifier), `Invalid import in ${filename}`);
      assert(publicImports.has(declaration.moduleSpecifier.text), `Non-public import in ${filename}`);
    }
    if (declarations.length > 0) {
      const importProbe = join(app, `${filename}.imports.mjs`);
      writeFileSync(importProbe, declarations.map((declaration) => declaration.getText(parsed)).join("\n"));
      execFileSync(process.execPath, [importProbe], { stdio: "inherit" });
    }
  }
  return app;
}

function installPacks(consumer) {
  execFileSync("npm", ["run", "build", "--workspace", "@ocelli/core", "--workspace", "@ocelli/react"], {
    cwd: root,
    stdio: "inherit",
  });
  writeFileSync(join(consumer, "package.json"), JSON.stringify({ private: true, type: "module" }));
  const tarballs = packages.map((name) => {
    const target = join(consumer, name);
    mkdirSync(target);
    execFileSync("npm", ["pack", "--quiet", "--pack-destination", target], {
      cwd: join(root, "packages", name),
      encoding: "utf8",
    });
    const packs = readdirSync(target).filter((file) => file.endsWith(".tgz"));
    assert.equal(packs.length, 1, `Expected one @ocelli/${name} tarball`);
    return join(target, packs[0]);
  });
  execFileSync("npm", ["install", "--no-audit", "--no-fund", ...tarballs], { cwd: consumer, stdio: "inherit" });
  for (const file of tarballs) {
    const sha256 = createHash("sha256").update(readFileSync(file)).digest("hex");
    console.log(`${basename(file)} sha256 ${sha256}`);
  }
}

const studies = [
  { "0020000D": { vr: "UI", Value: ["2.25.2941"] } },
  { "0020000D": { vr: "UI", Value: ["2.25.2942"] } },
];

const mime = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".wasm": "application/wasm",
};

function serveApp(dist) {
  return createServer((request, response) => {
    const url = new URL(request.url, "http://localhost");
    if (url.pathname === "/dicomweb/studies") {
      if (url.searchParams.get("limit") !== "20" || request.headers.accept !== "application/dicom+json") {
        response.writeHead(400).end();
        return;
      }
      response.writeHead(200, { "Content-Type": "application/dicom+json" }).end(JSON.stringify(studies));
      return;
    }

    const path = url.pathname === "/" ? "/index.html" : url.pathname;
    if (!/^\/(?:assets\/)?[\w.-]+$/u.test(path)) {
      response.writeHead(404).end();
      return;
    }
    try {
      const body = readFileSync(join(dist, path));
      response.writeHead(200, { "Content-Type": mime[extname(path)] ?? "application/octet-stream" }).end(body);
    } catch {
      response.writeHead(404).end();
    }
  });
}

const html = `<!doctype html><meta charset="utf-8"><output id="status">Loading Ocelli…</output>`;
const qidoPage = `${html}<script type="module" src="/qido-check.js"></script>`;

async function browserProof(consumer) {
  installPacks(consumer);
  const app = prepareExamples(consumer);
  writeFileSync(join(app, "qido.html"), qidoPage);
  writeFileSync(join(app, "qido-check.js"), `
import { searchStudies } from "./qido.js";
const base = new URL("/dicomweb/", location.href);
const count = await searchStudies(base.href, new URL("/wado", location.href).href);
document.querySelector("#status").textContent = \`Studies: \${count}\`;
`);
  writeFileSync(join(app, "vite.config.mjs"), `
import { fileURLToPath } from "node:url";

export default {
  build: { rollupOptions: { input: {
    main: fileURLToPath(new URL("./index.html", import.meta.url)),
    qido: fileURLToPath(new URL("./qido.html", import.meta.url)),
  } } },
};
`);
  const vite = join(root, "node_modules/vite/bin/vite.js");
  execFileSync(process.execPath, [vite, "build", app], { stdio: "inherit" });

  const require = createRequire(new URL("../../../tools/bench/package.json", import.meta.url));
  const { chromium } = require("playwright");
  const server = serveApp(join(app, "dist"));
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, portHost, resolve);
  });
  const url = `http://${portHost}:${server.address().port}`;
  try {
    const browser = await chromium.launch();
    try {
      const ready = await browser.newPage();
      const wasmResponse = ready.waitForResponse((response) => response.url().endsWith(".wasm"));
      await ready.goto(url);
      const wasm = await wasmResponse;
      assert.equal(wasm.status(), 200, "the emitted wasm asset must load");
      assert.equal(wasm.headers()["content-type"], "application/wasm");
      const wasmVersion = JSON.parse(readFileSync(join(consumer, "node_modules/@ocelli/wasm/package.json"), "utf8")).version;
      const readyMessage = `Ocelli ${wasmVersion} ready`;
      await ready.getByText(readyMessage, { exact: true }).waitFor();
      console.log(readyMessage);
      await ready.close();

      const missing = await browser.newPage();
      let aborted = 0;
      await missing.route("**/*.wasm", (route) => {
        aborted += 1;
        return route.abort();
      });
      await missing.goto(url);
      await missing.getByText(/CoreLoadFailed \(ready: false\).*check the \.wasm request/).waitFor();
      assert.equal(aborted, 1, "the missing-asset case must abort the real wasm request");
      console.log("CoreLoadFailed (ready: false) after aborting the wasm request");
      await missing.close();

      const qido = await browser.newPage();
      await qido.goto(`${url}/qido.html`);
      await qido.getByText("Studies: 2", { exact: true }).waitFor();
      console.log("Studies: 2");
    } finally {
      await browser.close();
    }
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
}

if (process.argv[2] === "--check") {
  prepareExamples(process.argv[3]);
  console.log("OK: packed README JavaScript parses and imports from public package entries");
} else {
  const consumer = realpathSync(mkdtempSync(join(tmpdir(), "ocelli-readme-")));
  try {
    await browserProof(consumer);
  } finally {
    rmSync(consumer, { recursive: true, force: true });
  }
}
