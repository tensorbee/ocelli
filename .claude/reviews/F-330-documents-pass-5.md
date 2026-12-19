# F-330 integration review, pass 5

**Reviewed**: proposed integration tree `0b91ca721464f486a7fe31cc2ad13d98bf19d11b`.
**Author / reviewer**: DeepSeek through OpenCode / Codex.
**Result**: 2 defects, 1 smell, 0 nitpicks

## D1, clean workspace installation fails

The viewer postinstall calls Vite while the import of generated/document-wasm.js
in Core still has no source file. Two independent npm ci runs exited 1 with
the same missing module. A checkout with existing build outputs hid this.
Generate the current release module before the viewer build and prove this
from a checkout with no previous generated files.

## D2, the stack consumer requests a removed dependency

The browser stack test looks for dcmjs relative to the external app manifest.
The independent packaged install rejects resolution there, so this test
would fail before calling the viewer. Resolve the development oracle in
the repository and verify the clean consumer independently.

## S1, obsolete provider mapping

The viewer Vite config keeps an external and output path for the retired
provider. Remove both to keep the production wiring consistent with the
served assets.
