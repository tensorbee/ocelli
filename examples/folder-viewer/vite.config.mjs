import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, URL } from "node:url";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [{
    name: "local-onnxruntime-web",
    async buildStart() {
      const require = createRequire(import.meta.url);
      const runtime = dirname(require.resolve("onnxruntime-web/webgpu"));
      const files = [
        ["ort.webgpu.min.mjs", join(runtime, "ort.webgpu.min.mjs")],
        ["ort-wasm-simd-threaded.asyncify.mjs", join(runtime, "ort-wasm-simd-threaded.asyncify.mjs")],
        ["ort-wasm-simd-threaded.asyncify.wasm", join(runtime, "ort-wasm-simd-threaded.asyncify.wasm")],
        ["LICENSE", new URL("../../ci/notices/npm/onnxruntime-web-1.30.0/LICENSE", import.meta.url)],
      ];
      for (const [name, path] of files) {
        this.emitFile({ type: "asset", fileName: "onnxruntime-web/" + name, source: await readFile(path) });
      }
    },
  }, {
    name: "viewer-select-viewport-style",
    transform(source, id) {
      if (!id.replaceAll("\\", "/").endsWith("/@radix-ui/react-select/dist/index.mjs")) return null;
      // The static viewer stylesheet provides this rule. Omit the duplicate
      // runtime style element from the pinned Radix Viewport.
      const styleElement = /\/\* @__PURE__ \*\/ jsx\(\s*"style",\s*\{\s*dangerouslySetInnerHTML: \{\s*__html: `\[data-radix-select-viewport\][^`]*`\s*\},\s*nonce\s*\}\s*\),/;
      if (!styleElement.test(source)) this.error("Radix Select Viewport styles changed. Check the viewer's static rule.");
      return source.replace(styleElement, "");
    },
  }],
  resolve: {
    alias: [{
      find: /^react-remove-scroll-bar$/,
      replacement: fileURLToPath(new URL("./src/fixed-page-scrollbar.ts", import.meta.url)),
    }],
  },
  build: {
    rollupOptions: {
      input: {
        "viewer-select": "src/viewer-select.tsx",
        "rendered-capture": "src/rendered-capture.ts",
        "gpu-inference": "src/gpu-inference.ts",
        "display-window": "src/display-window.ts",
      },
      preserveEntrySignatures: "strict",
      // F-330 retired the dcmjs provider. The rendered capture imports the
      // Core source directly and bundles the generated document module, so
      // the build generates that release module first. No runtime file names
      // the retired asset.
      output: { entryFileNames: "[name].js" },
      onwarn(warning, warn) {
        if (warning.code === "MODULE_LEVEL_DIRECTIVE" && warning.message.includes('"use client"')) return;
        warn(warning);
      },
    },
  },
});
