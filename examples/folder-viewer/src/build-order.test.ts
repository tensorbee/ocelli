import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (relative: string): string => readFileSync(new URL(relative, import.meta.url), "utf8");

/**
 * F-330. The viewer build imports Core source, which imports the generated
 * document module. A clean install has no generated module yet, so the
 * production Wasm build must run before both the postinstall and a direct
 * `npm run build -w @ocelli/folder-viewer`.
 */
describe("the folder viewer's clean build", () => {
  it("generates the production document module before either build path", () => {
    const manifest = JSON.parse(read("../package.json")) as { scripts: Record<string, string> };
    expect(manifest.scripts.generate).toBe("node ../../scripts/document_wasm.mjs");
    expect(manifest.scripts.prebuild).toBe("npm run generate");
    expect(manifest.scripts.build).toBe("vite build");
    expect(manifest.scripts.postinstall).toBe("npm run build");
  });

  it("wires no retired dcmjs asset into the viewer build", () => {
    const config = read("../vite.config.mjs");
    expect(config).not.toMatch(/external:\s*\[[^\]]*dcmjs/u);
    expect(config).not.toContain("/lib/dcmjs.js");
    expect(config).not.toContain("paths: { dcmjs");
  });

  it("resolves the stack consumer's oracle outside the packed app", () => {
    const source = read("../../../packages/core/browser/stack-consumer.mjs");
    expect(source).not.toContain('createRequire(join(app, "package.json"))("dcmjs")');
    expect(source).toContain('createRequire(join(root, "packages/core/package.json"))("dcmjs")');
    expect(source).toContain('for (const name of ["dcmjs", "adm-zip"])');
    expect(source).toContain("AC5: the consumer installed");
  });
});
