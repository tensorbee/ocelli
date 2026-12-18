# F-330 review, pass 2

**Reviewed**: staged `e0ab6bfbf2677d0ab00d4cee4e7606021e0110f2` over `c9a09778ebce384aaeed9a2e7cf87878714659f2`. No unstaged edits. The packed build used `f164c5e8e56fc157d36e634a77c7759daadb6669`. The later changes affect the guard catalogue and generated runbook only.
**Author / reviewer**: DeepSeek through OpenCode / Codex. The reviewer coordinated design and ran independent synthetic compatibility and product checks.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

D1 closed. Basic captures allow 64 MiB of pixels plus separate dataset
and envelope space. S1 closed. All six writers transfer the owned object
into part10. A detached ArrayBuffer had exposed an additional TypeError
across all five readers during development, and null lists used to escape
validation in the report writers. Replayed both conditions and the adjacent
invalid cases against the legacy bridge. The loader failure remains distinct.

## Evidence

Linux, Node 24.23.0. Core 0.1.1 tarball SHA-256
`b7dd3a47dfd81fa94ff7347d78142c6cd7408e8deff5901cac89546020e8af01`.
Viewer release SHA-256 `b0855c09358ea3a3161c09bc449f568ea4e817c1265c7fce80645758b3f20813`.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| npm pack for Wasm, Core and React, npm install and npm ls --all in empty external directory | Three local 0.1.1 tarballs | Current | 0, six packages. No dcmjs or adm-zip in installed lock or resolution from any of the three packages |
| Node installed-package comparison with the prior public bridge and independent pydicom projection | 61 writer cases and 26 reader cases across 11 calls | Current | Legacy self 0. Strict comparison 1, only three value differences. Checked each tree after accounting for the required SR root CONTAINER addition. No cross-reader failures |
| Temporary compiled caller mutation, capture payload offset 8 to 7 | Copy of installed dist | Current | 1, eight additional capture failures. The 2 by 2 output gained a leading byte |
| Node writeSecondaryCapture and readSecondaryCapture | 8192 square then 15 square. Additional 4096 and 4095 by 2049 nonconstant rasters, offset 13 | Current | 0, every byte exact including both old and new combinations for the offset rasters |
| Node legacy API differential | Detached buffer and view, null, undefined, empty object, empty array and negative length | Current | 0, same return or exception categories |
| Playwright bundled and import-map cold starts | Installed Core, Chrome 159.0.8154.112, one injected first compilation failure | Current | 0, lazy import, named CoreLoadFailed, retry succeeded and warm reuse. First successful operation 8.7 and 8.1 ms respectively in one run |
| Release CSP control and node documents.mjs, marks.mjs and documents.mjs --remote-capture | Local and remote synthetic inputs on the viewer, normal browser scripts | Current | Each 0. Exact RGB and monochrome, saved marks and Key Objects reopened, remote pixels matched. Chrome policy refused JavaScript evaluation and injected inline script, and removal of Wasm permission refused the document call |
| python3 scripts/decode_graph_check.py | Worker graph | Current | 0 |
| npm test and python3 scripts/package_check.py --no-publish-dry-run | Author checks before guard-only edits | Prior receipt | 2656 tests passed, installed smoke and embedded module comparison passed. Document Wasm 1,014,485 bytes and 486,587 gzip |
| Targeted guard probes | Author rerun after stale exception and graph controls were fixed | Prior receipt | 21 refusals on five guards and six green controls |

The first unmodified local save timed out in pass 1. The diagnostic run,
two unchanged repeats and this release rerun passed. No timing threshold
changed. Single startup observations are diagnostic. The full feature and
integrated sprint gates are separate checks. No external app parity claimed.

## Defects

None remaining in this coverage.

## Smells and nitpicks

None.
