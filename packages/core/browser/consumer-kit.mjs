// F-304. The consumer install, the static server and the temp directory
// lifecycle, shared by the README proof (F-294) and the stack consumer
// proof. Moved out of readme.mjs with their behaviour unchanged. The server
// gained one optional header map, applied to every response it writes.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, mkdirSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

export const root = fileURLToPath(new URL("../../..", import.meta.url));
export const packages = ["core", "react", "wasm"];
export const portHost = "127.0.0.1";

export const mime = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".wasm": "application/wasm",
};

/**
 * Build core and react, pack the three packages from this tree into
 * `consumer`, and install them there. With no `manifest` the consumer's
 * package.json is the README proof's and the tarballs are named on the
 * install command line, as before. A `manifest` is written instead, with
 * each `@ocelli/*` dependency replaced by its tarball path, and installed as
 * it stands. Returns each tarball's path and SHA-256, printed as they are
 * computed.
 */
export function installPacks(consumer, manifest = null) {
  execFileSync("npm", ["run", "build", "--workspace", "@ocelli/core", "--workspace", "@ocelli/react"], {
    cwd: root,
    stdio: "inherit",
  });
  const tarballs = packages.map((name) => {
    const target = join(consumer, name);
    mkdirSync(target);
    execFileSync("npm", ["pack", "--quiet", "--pack-destination", target], {
      cwd: join(root, "packages", name),
      encoding: "utf8",
    });
    const packs = readdirSync(target).filter((file) => file.endsWith(".tgz"));
    assert.equal(packs.length, 1, `Expected one @ocelli/${name} tarball`);
    return { name, file: join(target, packs[0]) };
  });
  if (manifest === null) {
    writeFileSync(join(consumer, "package.json"), JSON.stringify({ private: true, type: "module" }));
    execFileSync("npm", ["install", "--no-audit", "--no-fund", ...tarballs.map(({ file }) => file)], {
      cwd: consumer,
      stdio: "inherit",
    });
  } else {
    const dependencies = { ...manifest.dependencies };
    for (const { name, file } of tarballs) {
      assert(Object.hasOwn(dependencies, `@ocelli/${name}`), `the consumer manifest must name @ocelli/${name}`);
      dependencies[`@ocelli/${name}`] = `file:${file}`;
    }
    writeFileSync(join(consumer, "package.json"), JSON.stringify({ ...manifest, dependencies }, null, 2));
    execFileSync("npm", ["install", "--no-audit", "--no-fund"], { cwd: consumer, stdio: "inherit" });
  }
  return tarballs.map(({ name, file }) => {
    const sha256 = createHash("sha256").update(readFileSync(file)).digest("hex");
    console.log(`${basename(file)} sha256 ${sha256}`);
    return { name, file, sha256 };
  });
}

/**
 * Listen on a free localhost port. Every header in `headers` is set on
 * every response before `handler` writes it, error answers included.
 */
export async function listen(handler, headers = {}) {
  const server = createServer((request, response) => {
    for (const [name, value] of Object.entries(headers)) response.setHeader(name, value);
    handler(request, response);
  });
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, portHost, resolve);
  });
  return {
    server,
    origin: `http://${portHost}:${server.address().port}`,
    close: () => new Promise((resolve) => {
      server.closeAllConnections?.();
      server.close(resolve);
    }),
  };
}

/**
 * Run `body` with a fresh temp directory, removed afterwards whatever the
 * outcome. With `keep` the directory is printed and left in place.
 */
export async function withConsumerDir(prefix, body, { keep = false } = {}) {
  const consumer = realpathSync(mkdtempSync(join(tmpdir(), prefix)));
  try {
    return await body(consumer);
  } finally {
    if (keep) console.log(`kept ${consumer}`);
    else rmSync(consumer, { recursive: true, force: true });
  }
}
