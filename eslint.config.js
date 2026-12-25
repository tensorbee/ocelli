import js from "@eslint/js";
import tseslint from "typescript-eslint";
import reactHooks from "eslint-plugin-react-hooks";

// HLD section 17.2, NEVER CACHE THE VIEW.
//
//   "A module-level `const HEAP = new Uint8Array(wasm.memory.buffer)` is the
//    classic failure. Any wasm memory growth relocates the ArrayBuffer and
//    detaches every outstanding view; the next write silently targets a
//    detached buffer or throws far from the cause. Add an ESLint rule banning
//    `new Uint8Array(wasm.memory.buffer)` outside the two functions that are
//    allowed to do it."
//
// The view rule is type-aware. It asks TypeScript for the receiver of
// `.buffer`, so a parameter, assignment, call result, getter, renamed field,
// for-of binding or computed access cannot hide WebAssembly.Memory behind a
// different spelling. This is deliberately narrower than banning every view
// over every ArrayBuffer. `decodeRecord` builds a safe DataView over its
// caller-owned Uint8Array and remains legal.
const TYPED_ARRAY_CONSTRUCTORS = new Set([
  "BigInt64Array",
  "BigUint64Array",
  "DataView",
  "Float32Array",
  "Float64Array",
  "Int8Array",
  "Int16Array",
  "Int32Array",
  "Uint8Array",
  "Uint8ClampedArray",
  "Uint16Array",
  "Uint32Array",
]);

const WASM_VIEW_RULE = "ocelli/no-wasm-memory-view";
const WASM_VIEW_MESSAGE =
  "Do not build a view over WebAssembly.Memory here. Any wasm memory growth " +
  "detaches it and the next write fails far from the cause. Build the view " +
  "only in packages/core/src/bulk.ts or packages/core/src/panic.ts, use it " +
  "immediately, and let it go. See HLD section 17.2.";

function memberName(node) {
  if (!node.computed && node.property.type === "Identifier") {
    return node.property.name;
  }
  if (node.computed && node.property.type === "Literal") {
    return node.property.value;
  }
  return undefined;
}

function hasGlobalSymbol(checker, type, names) {
  const members = type.isUnionOrIntersection() ? type.types : [type];
  return members.some((member) => {
    const resolved = checker.getBaseConstraintOfType(member) ?? member;
    const symbol = resolved.aliasSymbol ?? resolved.getSymbol();
    return symbol !== undefined && names.has(checker.getFullyQualifiedName(symbol));
  });
}

function isTypedArrayConstruction(checker, nodeMap, callee) {
  const type = checker.getTypeAtLocation(nodeMap.get(callee));
  return type.getConstructSignatures().some((signature) =>
    hasGlobalSymbol(
      checker,
      checker.getReturnTypeOfSignature(signature),
      TYPED_ARRAY_CONSTRUCTORS,
    ),
  );
}

const noWasmMemoryViewRule = {
  meta: {
    type: "problem",
    docs: { description: "ban ephemeral views over wasm linear memory" },
    schema: [],
    messages: { detachedView: WASM_VIEW_MESSAGE },
  },
  create(context) {
    const services = context.sourceCode.parserServices;
    const checker = services.program?.getTypeChecker();
    const nodeMap = services.esTreeNodeToTSNodeMap;
    if (checker === undefined || nodeMap === undefined) {
      throw new Error(
        `${WASM_VIEW_RULE} requires TypeScript project-service information`,
      );
    }
    return {
      NewExpression(node) {
        if (!isTypedArrayConstruction(checker, nodeMap, node.callee)) {
          return;
        }
        const argument = node.arguments[0];
        if (
          argument?.type !== "MemberExpression" ||
          memberName(argument) !== "buffer"
        ) {
          return;
        }
        const receiver = nodeMap.get(argument.object);
        if (
          hasGlobalSymbol(
            checker,
            checker.getTypeAtLocation(receiver),
            new Set(["WebAssembly.Memory"]),
          )
        ) {
          context.report({ node, messageId: "detachedView" });
        }
      },
    };
  },
};

const ocelliPlugin = {
  rules: { "no-wasm-memory-view": noWasmMemoryViewRule },
};

// Keep the syntax refusal for aliases of the buffer itself. Once `.buffer`
// has been stored in a variable its type is only ArrayBuffer and its wasm
// provenance is intentionally gone from the TypeScript type system.
const NO_CACHED_WASM_MEMORY_ALIAS = {
  selector:
    'VariableDeclarator[init.property.name="memory"],' +
    'VariableDeclarator[init.property.name="buffer"]' +
    '[init.object.property.name="memory"],' +
    'VariableDeclarator > ObjectPattern > Property[key.name="memory"]',
  message:
    "Do not take wasm memory or its buffer out into a binding here. A view " +
    "built over the alias is the same hazard as a view built over " +
    "`wasm.memory.buffer`, and renaming what it is reached through is what " +
    "makes it invisible to a lint. Build the view inside " +
    "packages/core/src/bulk.ts, immediately after the alloc that returns " +
    "the pointer, use it, and let it go. See HLD section 17.2.",
};

const RESTRICTED = "no-restricted-syntax";
const SYNTAX_BAN = [NO_CACHED_WASM_MEMORY_ALIAS];

// The file lists permitted to switch the ban off, and nothing else may. Each
// appears exactly once. The reasoning for each is at the block that uses it.
const ALLOWED_TO_DISABLE = [
  ["packages/core/src/bulk.ts", "packages/core/src/panic.ts"],
  ["packages/core/src/*.test.ts"],
];

/**
 * Refuse a config that weakens either half of the wasm-memory ban anywhere.
 */
function assertTheBanIsIntact(config) {
  const disabledSyntax = [];
  const disabledTyped = [];
  let enforcedSyntax = 0;
  let enforcedTyped = 0;
  for (const entry of config) {
    const setting = entry?.rules?.[RESTRICTED];
    const where = JSON.stringify(entry.files ?? null);
    if (setting !== undefined) {
      const level = Array.isArray(setting) ? setting[0] : setting;
      if (level === "off" || level === 0) {
        disabledSyntax.push(where);
      } else {
        const selectors = Array.isArray(setting) ? setting.slice(1) : [];
        if (
          level !== "error" ||
          selectors.length !== SYNTAX_BAN.length ||
          !SYNTAX_BAN.every((rule, index) => selectors[index] === rule)
        ) {
          throw new Error(
            `eslint.config.js: the block for ${where} weakens ${RESTRICTED}`,
          );
        }
        enforcedSyntax += 1;
      }
    }
    const typed = entry?.rules?.[WASM_VIEW_RULE];
    if (typed === "off" || typed === 0) {
      disabledTyped.push(where);
    } else if (typed !== undefined) {
      if (typed !== "error") {
        throw new Error(
          `eslint.config.js: the block for ${where} weakens ${WASM_VIEW_RULE}`,
        );
      }
      enforcedTyped += 1;
    }
  }
  if (enforcedSyntax !== 1 || enforcedTyped !== 1) {
    throw new Error(
      `eslint.config.js: expected one enforcement block for ${RESTRICTED} ` +
        `and ${WASM_VIEW_RULE}, got ${enforcedSyntax} and ${enforcedTyped}`,
    );
  }
  const allowed = ALLOWED_TO_DISABLE.map((files) => JSON.stringify(files));
  const exact = (disabled) =>
    disabled.length === allowed.length &&
    disabled.every((where) => allowed.includes(where));
  if (!exact(disabledSyntax) || !exact(disabledTyped)) {
    throw new Error(
      `eslint.config.js: wasm-memory allowances must be exactly ${allowed}`,
    );
  }
}

const config = tseslint.config(
  {
    ignores: [
      "**/dist/**",
      "**/pkg/**",
      // F-110. wasm-pack writes the decode worker here. The glue is generated,
      // the same as `pkg`, and the floor lint walks every file it can see.
      "**/pkg-decode/**",
      "**/pkg-checks/**",
      "**/pkg-waveform/**",
      "**/pkg-presentation/**",
      // F-241. The video worker's pack, generated by `bin/ocelli.sh
      // wasm-video`, for the same reason.
      "**/pkg-video/**",
      // F-242. The MPEG-2 worker's pack, generated by `bin/ocelli.sh
      // wasm-mpeg2`, for the same reason.
      "**/pkg-mpeg2/**",
      // F-203. The volume worker's pack, generated by `bin/ocelli.sh
      // wasm-volume`, for the same reason.
      "**/pkg-volume/**",
      // F-330. The document module's pack and the generated TypeScript
      // glue, for the same reason.
      "**/pkg-document/**",
      "packages/core/src/generated/**",
      "**/node_modules/**",
      // S49 operator ruling. `.claude/scratch` is gitignored local handoff
      // state, and flat-config ESLint does not read `.gitignore`, so a large
      // scratch tree failed the floor lint in S48.
      ".claude/scratch/**",
      // `**/` rather than a bare prefix: wasm-pack writes the panic-probe
      // module into `crates/ocelli-wasm/target/panic-probe`, which
      // `target/**` does not match, and eslint would then lint generated
      // wasm-bindgen glue.
      "**/target/**",
      // The benchmark harness's run output (F-006). Gitignored, and it holds a
      // COPY of the wasm-pack glue plus the page that loads it, so without this
      // eslint lints generated wasm-bindgen output and a second copy of a page
      // it already lints in place. `**/dist/**` covers the oracle's equivalent
      // and does not reach here, because this directory is named for a run
      // record rather than for a bundle.
      "tools/bench/out/**",
      "corpus/**",
      // F-304. The browser consumer template compiles only against the
      // installed tarballs, so the runner type-checks it with its own pinned
      // TypeScript in a temp directory outside the workspace.
      "packages/core/browser/stack-consumer/**",
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  {
    // F-227 acceptance helper runs as a classic script in the existing page.
    // These are its actual browser and page lexical inputs, not new APIs.
    files: ["tools/bench/export_active_window_check.js"],
    languageOptions: {
      sourceType: "script",
      globals: {
        window: "readonly", document: "readonly", URL: "readonly", Blob: "readonly",
        setTimeout: "readonly", cacheGeneration: "readonly", activeViewport: "readonly",
        seriesOf: "readonly", seriesWindowJobs: "readonly", currentImage: "readonly",
        seriesWindowRefused: "readonly", seriesWindows: "readonly", seriesHeader: "readonly",
      },
    },
  },
  {
    // The single typed enforcement block, and the worker files that join it
    // (F-202 plan D7, S6). The workers are production JavaScript with no
    // tsconfig of their own, so they are typechecked here through the
    // project service's default project instead of failing project lookup,
    // under the same two memory-view rules as the TypeScript sources. Their
    // worker global scope is named readonly in the same block, which keeps
    // `no-undef` live for the workers: a typo in one of these names is red.
    // Naming them is harmless to the TypeScript files, whose `no-undef` the
    // typescript-eslint recommended overrides already disable. The decode
    // worker, the render worker and the decode probe script exist and join
    // here. The two-file allowance list below is unchanged, and no third
    // allowance is granted.
    files: [
      "**/*.{ts,tsx}",
      "examples/folder-viewer/src/decode-worker.js",
      "examples/folder-viewer/src/render-worker.js",
      "examples/folder-viewer/src/volume-worker.js",
      "examples/viewer-react/probe-decode-worker.mjs",
    ],
    languageOptions: {
      parserOptions: {
        projectService: {
          allowDefaultProject: [
            "vitest.config.ts",
            "vitest.boundary.config.ts",
            "examples/viewer-react/vite.config.ts",
            "examples/folder-viewer/src/decode-worker.js",
            "examples/folder-viewer/src/render-worker.js",
            "examples/folder-viewer/src/volume-worker.js",
            "examples/viewer-react/probe-decode-worker.mjs",
          ],
        },
        tsconfigRootDir: import.meta.dirname,
      },
      globals: {
        self: "readonly",
        postMessage: "readonly",
        onmessage: "readonly",
        OffscreenCanvas: "readonly",
        MessageChannel: "readonly",
        MessagePort: "readonly",
        MessageEvent: "readonly",
        Event: "readonly",
        fetch: "readonly",
        WebAssembly: "readonly",
        navigator: "readonly",
        console: "readonly",
        performance: "readonly",
        setTimeout: "readonly",
        clearTimeout: "readonly",
        Error: "readonly",
        Promise: "readonly",
        URL: "readonly",
        Blob: "readonly",
      },
    },
    plugins: { ocelli: ocelliPlugin },
    rules: {
      "no-restricted-syntax": ["error", ...SYNTAX_BAN],
      [WASM_VIEW_RULE]: "error",
    },
  },
  {
    // The TWO files permitted to build a view over linear memory, which is
    // what HLD section 17.2 says: "outside the two functions that are allowed
    // to do it". The specification expected two and this repository had one
    // only because nothing else needed linear memory yet.
    //
    // `bulk.ts` writes bytes down, between an `alloc` and the `commit` that
    // takes ownership back. `panic.ts` reads the panic record up, AFTER the
    // instance has trapped, which is the safest possible instance of the
    // hazard the rule guards: no wasm code can run, so memory cannot grow
    // between the view's construction and its last use.
    //
    // Widening this list is a design-plan decision and
    // `.claude/plans/F-005-design.md` item F is the one that added the second
    // entry. A THIRD is not granted: `packages/core/src/ring.ts` will need one
    // when F-101 gives it a real ring to drain, and that is F-101's plan to
    // argue.
    files: ["packages/core/src/bulk.ts", "packages/core/src/panic.ts"],
    rules: {
      "no-restricted-syntax": "off",
      [WASM_VIEW_RULE]: "off",
    },
  },
  {
    // A SEPARATE block, deliberately not folded into the production list
    // above, because it is a different category and merging the two would
    // make the production allowance read as three files when it is two.
    //
    // `panic.test.ts` constructs its own `new WebAssembly.Memory(...)` and
    // builds a view over it to write the fixture record. There is no module,
    // no `alloc` and nothing that can grow that memory, so HLD 17.2's hazard,
    // a cached view detaching when linear memory grows, cannot arise. The rule
    // is syntactic and cannot tell a standalone memory from the core's.
    //
    // This surfaced in the S03 sprint review and is worth recording. The rule
    // matched only `new DataView(wasm.memory.buffer)` and missed
    // `const { memory } = wasm; new DataView(memory.buffer)`, which is what
    // this repository actually writes. Tightening it to catch the destructured
    // shape is what made this file visible. It was never exempt, it was never
    // matched.
    files: ["packages/core/src/*.test.ts"],
    rules: {
      "no-restricted-syntax": "off",
      [WASM_VIEW_RULE]: "off",
    },
  },
  {
    files: ["packages/react/**/*.{ts,tsx}", "examples/**/*.{ts,tsx}"],
    plugins: { "react-hooks": reactHooks },
    rules: reactHooks.configs.recommended.rules,
  },
  {
    // F-039's browser proof. The file runs under node and the callback it
    // hands to Playwright runs in the oracle Chromium, so both sets of
    // globals are named. It is not a wasm memory view and it does not touch
    // the allowance list above.
    files: ["packages/core/offscreen-canvas.mjs"],
    languageOptions: {
      globals: {
        console: "readonly",
        process: "readonly",
        URL: "readonly",
        document: "readonly",
        Worker: "readonly",
        setTimeout: "readonly",
        clearTimeout: "readonly",
        Error: "readonly",
      },
    },
  },
  {
    // F-241's library video proof. It runs under node and drives a real
    // Chrome whose page and workers use the browser globals named below.
    // It is not a wasm memory view and does not touch the allowance list.
    files: ["packages/core/browser/*.mjs"],
    languageOptions: {
      globals: {
        console: "readonly",
        process: "readonly",
        URL: "readonly",
        document: "readonly",
        Worker: "readonly",
        VideoFrame: "readonly",
        ImageBitmap: "readonly",
        OffscreenCanvas: "readonly",
        DOMException: "readonly",
        MessageEvent: "readonly",
        requestAnimationFrame: "readonly",
        performance: "readonly",
        window: "readonly",
        self: "readonly",
        fetch: "readonly",
        crypto: "readonly",
        setTimeout: "readonly",
        clearTimeout: "readonly",
        Promise: "readonly",
        Error: "readonly",
      },
    },
  },
  {
    // F-042's WebGL2 proof. The file runs under node. The callback it
    // hands to Playwright runs in Chromium, so both sets of globals are
    // named. It is not a wasm memory view and it does not touch the
    // allowance list.
    files: ["tools/tier-b/**/*.mjs"],
    languageOptions: {
      globals: {
        console: "readonly",
        process: "readonly",
        URL: "readonly",
        document: "readonly",
      },
    },
  },
  {
    // F-X002's SwiftShader proof. The file runs under node. The callback
    // it hands to Playwright runs in Chromium, so both sets of globals
    // are named. It is not a wasm memory view and it does not touch the
    // allowance list.
    files: ["tools/swiftshader/**/*.mjs"],
    languageOptions: {
      globals: {
        console: "readonly",
        process: "readonly",
        URL: "readonly",
        document: "readonly",
      },
    },
  },
  {
    // F-228's CSP probes run under node and the callbacks they
    // pass to Playwright run in the acceptance Chromium, so both sets of
    // globals are named. It is not a wasm memory view and it does not touch
    // the allowance list.
    files: ["examples/viewer-react/csp-probe.mjs", "examples/folder-viewer/csp-probe.mjs"],
    languageOptions: {
      globals: {
        console: "readonly",
        process: "readonly",
        URL: "readonly",
        document: "readonly",
        window: "readonly",
        fetch: "readonly",
        DOMParser: "readonly",
        CanvasRenderingContext2D: "readonly",
        currentGeneration: "readonly",
        activeViewport: "readonly",
        currentImage: "readonly",
        imageToClient: "readonly",
        dragWindow: "readonly",
        notes: "readonly",
        showIndex: "readonly",
      },
    },
  },
  {
    // The repository's own node scripts. Plain ESM JavaScript, run by
    // `bin/ocelli.sh`, never bundled and never shipped. The globals are listed
    // rather than pulled from a `globals` package, for the reason the oracle
    // block below gives, and `no-undef` still catches a typo in any of them.
    files: ["scripts/**/*.mjs"],
    languageOptions: {
      globals: {
        console: "readonly",
        process: "readonly",
        WebAssembly: "readonly",
        TextDecoder: "readonly",
        TextEncoder: "readonly",
        URL: "readonly",
      },
    },
  },
  {
    // The oracle harness (F-010). Plain ESM JavaScript rather than TypeScript,
    // and the only part of the repository whose files run in BOTH node and a
    // browser: `tools/oracle/src/voi.mjs` is bundled into the render page and
    // is also imported under node by the unit tests, so the window a frame is
    // rendered with and the window recorded in its sidecar come from one
    // tested function.
    //
    // The globals are listed rather than pulled from a `globals` package,
    // because adding a dependency to name a dozen identifiers is worse than
    // naming them. `no-undef` still catches a typo in any of them.
    files: ["tools/oracle/**/*.mjs"],
    ignores: ["tools/oracle/page/**"],
    languageOptions: {
      globals: {
        Buffer: "readonly",
        process: "readonly",
        console: "readonly",
        globalThis: "readonly",
        URL: "readonly",
        structuredClone: "readonly",
        setTimeout: "readonly",
        clearTimeout: "readonly",
      },
    },
  },
  {
    // The render page, and only it. The split runs both ways: the node block
    // above excludes this directory, and this block grants no node globals, so
    // `no-undef` catches a driver file reaching for `document` and a page file
    // reaching for `process`.
    files: ["tools/oracle/page/**/*.mjs"],
    languageOptions: {
      globals: {
        window: "readonly",
        document: "readonly",
        navigator: "readonly",
        crypto: "readonly",
        atob: "readonly",
        btoa: "readonly",
        File: "readonly",
        CustomEvent: "readonly",
      },
    },
  },
  {
    // The benchmark harness (F-006). Plain ESM JavaScript, node only, and the
    // split against the page block below runs both ways for the reason the
    // oracle's pair gives: `no-undef` then catches a driver file reaching for
    // `document` and a page file reaching for `process`.
    //
    // The globals are listed rather than pulled from a `globals` package, the
    // same choice the two blocks above make.
    files: ["tools/bench/**/*.mjs"],
    ignores: ["tools/bench/page/**"],
    languageOptions: {
      globals: {
        process: "readonly",
        console: "readonly",
        URL: "readonly",
        setTimeout: "readonly",
        clearTimeout: "readonly",
      },
    },
  },
  {
    // F-277's instrument runs under node and drives the viewer's HTTP server
    // with the runtime's own fetch, so that one node global is named here and
    // `no-undef` still catches a typo. Its Buffer is imported from
    // node:buffer like every other bench file's.
    files: ["tools/bench/src/runners/viewer_auto_window_peak.mjs"],
    languageOptions: { globals: { fetch: "readonly" } },
  },
  {
    // F-277's runner test builds a vm context whose child-process fakes
    // deliver on the node microtask and macrotask queues, so those two node
    // globals are named here and `no-undef` still catches a typo. Its Buffer
    // is imported from node:buffer like every other bench test's.
    files: ["tools/bench/tests/viewer_auto_window_peak_test.mjs"],
    languageOptions: { globals: {
      queueMicrotask: "readonly",
      setImmediate: "readonly",
    } },
  },
  {
    // F-252's cursor work test drains the hook's promise resolution on the
    // node macrotask queue and reads the same performance clock the page's
    // hooks record with, so those two node globals are named here and
    // `no-undef` still catches a typo. Its Buffer is imported from
    // node:buffer like every other bench test's.
    files: ["tools/bench/tests/viewer_cursor_work_test.mjs"],
    languageOptions: { globals: {
      performance: "readonly",
      setImmediate: "readonly",
    } },
  },
  {
    // F-223 is a Node controller with callbacks serialized into the two real
    // browser pages. These names describe those execution contexts only.
    // No rule or wasm-memory allowance is changed.
    files: ["tools/bench/src/comparison_run.mjs", "tools/bench/tests/comparison_page_test.mjs"],
    languageOptions: { globals: {
      window: "readonly", document: "readonly", fetch: "readonly",
      CanvasRenderingContext2D: "readonly", MutationObserver: "readonly",
      KeyboardEvent: "readonly", requestAnimationFrame: "readonly", btoa: "readonly",
      activeViewport: "readonly", chooseWindow: "readonly", currentImage: "readonly",
      CACHE_BYTE_BUDGET: "readonly",
      // F-295 observes and releases the same page-owned caches in its
      // synthetic-only cohort. These are existing classic-script bindings.
      cacheBytes: "readonly", cache: "readonly", openIds: "readonly",
      readFolder: "readonly", restoredSource: "writable",
    } },
  },
  {
    // F-216's viewer workload driver. The file runs under node and takes the
    // node globals from the bench block above. The callbacks it hands to
    // Playwright run in Chromium against the folder viewer, so the browser
    // globals they use, other than the bench block's timers, are named here,
    // and `fetch` is used on both sides. It is not a wasm memory view and it
    // does not touch the allowance list. These names cover the whole file, so
    // the bench block's split does not catch this file's node side reaching
    // for `document` or a page name.
    //
    // The second set is the page's own. `examples/folder-viewer/src/page.html`
    // loads one classic script, so its top-level `let`, `const` and function
    // declarations are reachable by name from a Playwright callback. The one
    // the driver assigns is writable and the rest are read only. F-208 moved
    // the window and the image index into one record per viewport, which the
    // driver reaches through `activeViewport`.
    files: ["tools/bench/src/viewer_work.mjs"],
    languageOptions: {
      globals: {
        window: "readonly",
        document: "readonly",
        performance: "readonly",
        fetch: "readonly",
        queueMicrotask: "readonly",
        MutationObserver: "readonly",
        KeyboardEvent: "readonly",
        CanvasRenderingContext2D: "readonly",
        cacheBytes: "writable",
        cache: "readonly",
        activeViewport: "readonly",
        showIndex: "readonly",
        currentImage: "readonly",
        postPreview: "readonly",
        requestGrey: "readonly",
        drawGrey: "readonly",
      },
    },
  },
  {
    // F-203's MPR workload driver. The file runs under node and takes the
    // node globals from the bench block above, and its Buffer is imported
    // from node:buffer like every other bench file's. The callbacks it hands
    // to Playwright run in Chromium against the folder viewer, so the browser
    // globals they use, other than the bench block's timers, are named here.
    files: ["tools/bench/src/viewer_mpr_work.mjs"],
    languageOptions: {
      globals: {
        window: "readonly",
        document: "readonly",
        performance: "readonly",
        Event: "readonly",
      },
    },
  },
  {
    // F-252's cursor workload driver. The file runs under node and takes
    // the node globals from the bench block above, and its Buffer is
    // imported from node:buffer like every other bench file's. The
    // callbacks it hands to Playwright run in Chromium against the folder
    // viewer, so the browser globals they use, other than the bench block's
    // timers, are named here: the window and the clock the hooks record
    // with, the page's series list and viewport records, the page's own
    // mapping functions the exchange positions go through, and the 2d
    // raster context class the stack route's tier read checks against.
    files: ["tools/bench/src/viewer_cursor_work.mjs"],
    languageOptions: {
      globals: {
        window: "readonly",
        performance: "readonly",
        seriesList: "readonly",
        viewports: "readonly",
        imageToClient: "readonly",
        volumePlaneBox: "readonly",
        volumePlaneClient: "readonly",
        CanvasRenderingContext2D: "readonly",
      },
    },
  },
  {
    // F-208's browser checks of the folder viewer, the displayed aspect and
    // the pointer readout. They run under node and hand Playwright callbacks
    // that read the page's DOM and call the page's own top-level functions
    // by name. The readout check wraps `paintSelection` to inject a throw,
    // holds `paintTiles` at entry, and replaces `requestGrey` to fail a preview. The
    // changed-file check reads the id the page holds for a file through
    // `seriesByKey` and `filePosts`, before it rewrites that file, and counts
    // that file's grey keys through `fileSerials` and `cache`.
    files: ["examples/folder-viewer/tests/browser/**/*.mjs"],
    languageOptions: {
      globals: {
        process: "readonly",
        console: "readonly",
        URL: "readonly",
        setTimeout: "readonly",
        document: "readonly",
        imageToClient: "readonly",
        activeViewport: "readonly",
        paintSelection: "readonly",
        paintTiles: "writable",
        dropCache: "readonly",
        seriesByKey: "readonly",
        filePosts: "readonly",
        fileSerials: "readonly",
        cache: "readonly",
        Event: "readonly",
        window: "readonly",
        // S46 review remediation, auto.mjs logs tile labels with a
        // MutationObserver and window.mjs waits on the page's inflight map.
        MutationObserver: "readonly",
        inflight: "readonly",
        // F-279 observes the actual armed region gesture in a page callback.
        drag: "readonly",
        loadLibrary: "readonly",
        applyRegion: "writable",
        // F-215's marks.mjs reads the page's marks and key images, and
        // fetches the synthetic study's slices under node.
        notes: "readonly",
        keyImages: "readonly",
        // F-284's hold row reads the page's active cell across its two
        // cell wheel case, and its pass 6 rows read the page's held
        // sculpt drag and release its capture through the wrap.
        activeCell: "readonly",
        sculpt: "readonly",
        wrap: "readonly",
        // F-245 dicomweb.mjs hashes the canvas with crypto.subtle and reads the
        // page documents and cache generation to prove remote steps keep them.
        // The staged-release steps read the page's provider through
        // remoteProvider.
        crypto: "readonly",
        sessionDocuments: "readonly",
        cacheGeneration: "readonly",
        fetch: "readonly",
        remoteProvider: "readonly",
        // F-225's conformance.mjs times the page's paints and its report
        // requests from an init script, and reads the page's checks state
        // and its two busy counts when each request is sent. It raises and
        // lowers each busy count once to observe the wait.
        performance: "readonly",
        CanvasRenderingContext2D: "readonly",
        checks: "readonly",
        filePostsOpen: "writable",
        thumbRuns: "writable",
        // F-239's colour probe reads the page state and response headers.
        Headers: "readonly",
        location: "readonly",
        currentGeneration: "readonly",
        currentImage: "readonly",
        viewports: "readonly",
        // F-203's mpr rows read the page's selected mark, the delete keys'
        // target an MPR cell does not draw, N2's lead ruling after slice D
        // review pass 7.
        selected: "readonly",
        chooseWindow: "readonly",
        showIndex: "readonly",
        clearTimeout: "readonly",
        seriesOf: "readonly",
        cacheKey: "readonly",
        // F-246's pass 9 row reads the page's byte budget beside the
        // zoom-in change it counts, and the cache itself is named above.
        CACHE_BYTE_BUDGET: "readonly",
        PLAIN_VIEW: "readonly",
        // F-246's interpolation.mjs builds the corner line the draw reports
        // from the page's autoWords, and its refusal rows read the page's
        // mask flag around the toggle press.
        autoWords: "readonly",
        showPresentationMask: "readonly",
        // F-205's preferences.mjs spies on the page's storage accessor,
        // reads the whole origin's stores and counts the page's greys.
        Storage: "readonly",
        indexedDB: "readonly",
        caches: "readonly",
        // F-204's one-to-one.mjs reads the page's fitScale to compute the
        // clamp expectations from the measured cell, its entry centring case
        // reads the page's clientToImage, and its in-page decode and
        // init-script callback use the Image and MediaQueryList constructors.
        fitScale: "readonly",
        clientToImage: "readonly",
        Image: "readonly",
        MediaQueryList: "readonly",
        // F-283's view-tools.mjs drives the layout entry point and the lens
        // factor helper directly and reads the page's draft state. It names
        // getComputedStyle in its own global comment, as its neighbours do.
        // F-246's interpolation.mjs drives the page's own zoomAt for the
        // size-cap refusal row, whose zooms are synchronous page state
        // changes, and names getComputedStyle in its own global comment.
        // The pass 2 rows drive the choice entry point and the zoom link's
        // copy the same way, and view-tools's race row starts the Nearest
        // trial inside the task it reads.
        layoutViewport: "readonly",
        zoomAt: "readonly",
        copyZoom: "readonly",
        chooseInterpolation: "readonly",
        lensFactor: "readonly",
        draft: "readonly",
        // F-226's forget.mjs bounds its node-side census fetches with
        // AbortSignal.timeout, so a process that stops answering fails.
        AbortSignal: "readonly",
        // F-284's marks-history.mjs reads the page's annotation store and
        // the remote ownership the new controls refuse under, and review
        // pass 2's rows read the page's label writer. The page's
        // displayedImage is reached through globalThis there, because
        // other browser suites declare their own of the same name.
        annState: "readonly",
        remoteOwns: "readonly",
        noteText: "readonly",
        // F-252's cursor.mjs reads the page's plane box and its inverse
        // mapping, the pointer read-back through volumePoint, the plane
        // repaint the S6 row drives, and the link state the AC17
        // independence row asserts is unset. The D1 row reads the page's
        // exchange state, whose busy the dead flight's reply must leave,
        // and the frame slot beside it, so a settle waits for a scheduled
        // send as well.
        volumePlaneBox: "readonly",
        volumePlaneClient: "readonly",
        volumePoint: "readonly",
        paintOverlays: "readonly",
        links: "readonly",
        cursorState: "readonly",
        cursorFrame: "readonly",
      },
    },
  },
  {
    // The cold-start page, and only it. It is granted no node global, so a
    // page file reaching for `process` is caught, which matters here more than
    // usual: the whole point of the design is that timing is taken from the
    // page with `performance.now()` and never by instrumenting the module, so
    // the page and the driver must not be able to blur into each other.
    files: ["tools/bench/page/**/*.mjs"],
    languageOptions: {
      globals: {
        window: "readonly",
        document: "readonly",
        performance: "readonly",
        fetch: "readonly",
        WebAssembly: "readonly",
        globalThis: "readonly",
      },
    },
  },
  {
    // The Appendix A spike harnesses (F-X006, gates A1 and A2). Node-only
    // throwaway ESM, deleted when both gates are closed, and listed here for
    // the same reason the oracle block exists: `no-undef` should still catch a
    // typo, so the globals are named rather than switched off.
    //
    // `WebAssembly` is granted because these drivers instantiate a module
    // directly. **They do build a view over that module's linear memory**, and
    // that is deliberate rather than an oversight. The cached-wasm-view ban
    // above is scoped to `**/*.{ts,tsx}` and does not reach a `.mjs` file,
    // and the
    // allowance is NOT widened here. The harnesses obey section 17.2's actual
    // requirement anyway: each view is built immediately after the exported
    // `out_ptr()` that returns the offset, copied out with `.slice()`, and let
    // go. Nothing is cached across a call that could grow the memory.
    files: ["tools/spikes/**/*.mjs"],
    languageOptions: {
      globals: {
        Buffer: "readonly",
        console: "readonly",
        process: "readonly",
        WebAssembly: "readonly",
      },
    },
  },
);

assertTheBanIsIntact(config);

export default config;
