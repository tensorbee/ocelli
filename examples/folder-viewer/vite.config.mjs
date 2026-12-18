import { fileURLToPath, URL } from "node:url";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [{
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
