# F-330 integration review, pass 6

**Reviewed**: staged application tree `228997620b3c43436fbc8cf5edf2c137b5903e1c`, plus the pass 5 review and scope updates at `ad367734f4bdd8b2bffab6f910eb5023e188d2aa`.
**Author / reviewer**: DeepSeek through OpenCode / Codex.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Integration

Checked the three shared viewer files against the line counts from both
parents and their base. The complete union contained all 75 paths. All
single-owner files matched their owner exactly before integration repairs.

D1 closed. The postinstall invokes the build and prebuild generates the
release module. D2 closed. The independent stack oracle resolves in the
repository. The packed app is checked for both retired dependencies.
S1 closed. The obsolete external and output path are gone.

## Evidence

Linux, Node 24.23.0, Chrome 159.0.8154.112 for equipped volume runs.
Synthetic inputs only. These are focused checks on the integration.

| Selection | Execution and result |
|---|---|
| npm ci --no-audit --no-fund --prefer-offline and npm run build -w @ocelli/folder-viewer | Independent fresh checkout with no generated files or node_modules. Both exit 0. Vite reports a large capture chunk, 594.02 kB gzip |
| Normal npm pack for Wasm, Core and React then isolated npm install | A concurrent decode build interfered with packaging. Serial repeat passed. Neither retired package in the lock or resolvable from the app or packages |
| Legacy Node and pydicom comparison | Legacy self-check exit 0. Strict comparison exit 1. The only three differences were basic report root ValueType, now CONTAINER as documented in the plan. All four reader and writer combinations preserved 8392704 and 8390655 capture bytes exactly |
| Browser documents.mjs, plain, remote-capture, volume-capture, remote-volume-capture | All four exit 0. Local and remote pixels, acquired and volume canvas, held sources and changed ray camera |
| Browser marks.mjs | The first attempt timed out opening a partial series while prepack rebuilt Core. Two serial repeats exit 0 with unchanged Core files |
| Synthetic installed stack application | Exit 0, installed modules and workers loaded, development and built views were byte-identical. This harness includes additional policy checks outside the revised scope. Do not repeat it under that scope |

The worker's feature profile applies to its prepared commit alone. No
full verification receipt is claimed for the integration. The operator
excluded security checks and F-329 was carried. The sprint remains open.
