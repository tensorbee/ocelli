# F-330 review, pass 1

**Reviewed**: staged tree `5e6df2850098f2c4fa5bd2be9a2099513580d4a2` over `c9a09778ebce384aaeed9a2e7cf87878714659f2`. Concurrent census edits in ci/guard-probe-budget.json, docs/runbooks/guard-verification.md and scripts/guards/catalogue.py excluded from this pass.
**Author / reviewer**: DeepSeek through OpenCode / Codex. Codex coordinated the design and independently exercised the implementation.
**Result**: 1 defect, 1 smell, 0 nitpicks

## Acceptance challenged

AC1 to AC6 at the package, display and capture boundaries. Synthetic nonconstant
offset views expose prefix, suffix and final-pad mistakes. A 64 MiB raster
challenges the different writer, reader and dataset bounds. A separate
negative compilation control distinguishes loader failures from malformed input.
The declared package root retained its public document types. The former
internal part10 and documentModules helpers were outside that export.

## Evidence

Linux, Node 24.23.0, Playwright and release viewer SHA-256
`b0855c09358ea3a3161c09bc449f568ea4e817c1265c7fce80645758b3f20813`.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| node with installed Core and legacy bridge | 4096 and 4095 columns by 2049 rows, 13-byte offset | Earlier development probe | 0, both lengths exact in all four writer and reader pairings |
| Independent 61 writer and 26 reader synthetic cases | Prior 0.1.1 bridge, candidate Core packed from dist | Earlier development probe | Legacy self 0, candidate 1. Three differences limited to root Value Type CONTAINER in basic SR. Old readers accepted the new files |
| node examples/folder-viewer/tests/browser/documents.mjs | Release local MONOCHROME2 and RGB, mark and Key Object | Current | First exit 1 waiting for a download, diagnostic replay and two unchanged reruns exited 0 |
| Same script with --remote-capture and separate marks.mjs | Release remote and local sources | Current | Both 0. Exact remote capture and mark and key image reimport |
| Playwright release policy control | Chrome 159.0.8154.112, one pixel with value 17 | Current | 0. Main round trip 17, removal of Wasm permission produced CoreLoadFailed. Both refused injected inline script and Function. Help policies strict and retired asset 404 |
| node with built Core, writeSecondaryCapture and readSecondaryCapture | 8192 square followed by 15 square, endpoints 7 and 18 | Current | 1, first read null. Second read returned all 225 expected pixels |

## Defects

### D1, a valid writer result exceeds the reader budget

**Where**: packages/core/src/secondary-capture.ts:96, crates/ocelli-dicom/src/documents.rs:62 and :693
**What**: 8192 squared monochrome bytes fit the writer. Its 67,109,378-byte Part 10 output exceeds the reader's decoded dataset cap after the mandatory elements are included.
**Why it is wrong**: AC1 and AC4 require a readable capture with exact bytes.
**Evidence**: the Node round trip above failed on the first read and recovered on a smaller valid input.
**Scope and regression**: basic capture at the byte boundary. Budget pixel data and metadata explicitly and test the boundary and adjacent rejection through the package caller.

## Smells

### S1, cloning a complete owned document for serialization

**Where**: crates/ocelli-dicom/src/documents.rs:1812-1819
**What**: all six writers give part10 a temporary object by reference and drop it immediately. The clone for with_meta duplicates all owned values including the raster.
**Why it matters**: at D1 this can retain an additional 64 MiB in Wasm memory during encoding. Pass ownership to the consuming function. Check each public writer and unchanged capture bytes after the move.

## Nitpicks

None. Full build, integrated workflows and assurance of the amended guards remain outstanding.
