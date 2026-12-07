# F-294, Product-only README and runnable JavaScript usage in the npm package

**Status**: approved
**Epic ref**: E19.15
**Sprint**: S50
**Estimate**: 1w

## Normative source, transcribed

Repository release policy, `docs/RELEASE.md` preflight item 6:

> `npm pack` for each published package, with its contents listed.

The operator's S50 instruction defines the README audience and content. The
HLD does not specify a shared README format.

## What the specification does not cover

The repository README introduces the viewer and its features and explains how
to use them. The npm package README introduces the exported library and gives
plain JavaScript ESM instructions suitable for an app developer. Present
available product behavior, practical setup, and usage. Omit comparisons,
internal delivery history, benchmark commentary and contributor workflow.
Leave engineering reference material at its existing documentation entry
points. Include accurate release availability and serving prerequisites.

## Problem and reproducer

At `07c01219`, `README.md` mixes product instructions with a comparison
section, benchmark guidance, and development process. `packages/core/README.md`
describes the package internals with no runnable JavaScript entry point.
`scripts/package_check.py` confirms README presence in each packed artifact.
It does not exercise a code sample sourced from the package README.

## Scope, API and compatibility

Edit the root and `packages/core` README files, with short aligned setup
instructions in `packages/react` and `packages/wasm` where the packages have
distinct roles. Use public exports from the package root and the matching
WASM package. Show install, a real first operation, expected result and
relevant browser prerequisites. Use vanilla JavaScript. The first runnable browser example starts a module worker with Vite's
`new Worker(new URL('./ocelli-worker.js', import.meta.url), { type: 'module' })`
pattern. The worker imports
`loadCore` and `coreAvailable` from `@ocelli/core` and the default initializer
and `ocelli_version` from `@ocelli/wasm`. It initializes the actual shipped
module and posts the matching `VERSION` to the page. A second example uses
`DicomwebClient.searchStudies` with a configured base URL, bounded response
delivery and ordinary `fetch`. Verify it against a synthetic local HTTP
fixture. A separate React example is appropriate only for its own setup. Verify using
local tarballs. Registry publication stays under the release workflow.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller policy | Observable output |
|---|---|---|---|
| Repository visitor | `README.md`, folder viewer and `use.html` | Product features and first-use steps describe routes that ship | Reader can launch the viewer and choose a local or configured DICOMweb route |
| npm JavaScript developer | `packages/core/README.md`, `packages/core/src/index.ts`, `@ocelli/wasm` | ESM imports use exported package paths, matching versions and documented asset resolution | Example runs from an outside-workspace install |
| React and WASM package visitor | Corresponding published README and exports | Explain each package's role and link to the browser entry point | Package-specific setup matches the actual artifact |
| Package verification | `scripts/package_check.py` packed consumer | Use the code shipped in the artifact, one declared executable example per runnable route | Pack and smoke test fail on stale imports or an absent artifact |

## State transitions and invariants

Documentation and package verification are stateless. The example initializes
the module before doing work and shuts down owned resources if its chosen
export starts them. Existing consumers continue using the same exports.

## Ownership, commit and recovery

The package-build gate owns temporary packs and consumer installs. The release
workflow owns publication. A failed sample leaves package versions unchanged
and gives a failing check on the staged tree.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Stage |
|----|--------------------------------|--------------------|-------------------------------|-------|
| AC1 | Root README answers what the product does and how to use it | Review headings, claims, and user instructions against the visible viewer | Comparison prose surviving in a feature bullet, or a promised unavailable feature | Independent review |
| AC2 | Packed core README contains installation and runnable plain JS that uses exported APIs | Read directly from the tarball and syntax-check the designated browser block in the floor-safe package consumer | Checking workspace source instead of the tarball, TypeScript syntax in a JS block, or an import of a private file | Package gate |
| AC3 | A JS browser example produces its stated result and missing assets surface an actionable error | Run `node packages/core/browser/readme.mjs` with the real packed consumer, valid WASM fetch, aborted fetch and synthetic QIDO case | A successful import that never initializes or uses the public API | Integration |
| AC4 | Aligned setup docs for the published WASM and React support packages describe their actual entry points | Verification of all three tarballs and reviewer run of package-specific examples where documented | Including an unsupported direct WASM artifact path or a nonexistent React component | Package gate and independent review |

## Approach

The packages gate extracts the designated entry and worker JavaScript from the
packed core README, checks its syntax and confirms required files and exports
in the ordinary temporary consumer. Keep the floor independent of Playwright.
Run the same extracted files in a new browser proof under
`packages/core/browser/readme.mjs`: install the three local tarballs in a
temporary app, build that app with the workspace-pinned Vite CLI invoked
with the app root, and serve its `dist` over loopback with WASM MIME type.
Assert the displayed version and a real request for the emitted WASM.
A second run aborts that request and checks `CoreLoadFailed` and
`coreAvailable() === false`. Run the QIDO example against a two-row fixture
and assert the resulting study count. Both use the files from the external
consumer install. Put lengthy
viewer walkthroughs behind the existing product usage page. Keep factual
feature claims from the other S50 stories in the same final root edit.

## Dependencies, write ownership and resources

F-003 and F-116 are done. F-294 owns the final root README edit. Other S50
stories own their use and More pages. Packaging smoke tests reserve their
outside-workspace install and browser while running.

## Verification and evidence reuse

Run the packages gate and the existing applicable package consumer build or
browser selection. Record the tarball identities and observed example output.
Stage finished documentation before the feature profile. The proof expires
when the documented snippet, entry point, versions or artifact changes.

## Boundary and tier

- wasm-bindgen: unchanged
- Pixels across the boundary: no
- Render-loop allocation: none
- unsafe: none
- Tier A (WebGPU): existing behavior documented
- Tier B (WebGL2): existing behavior documented
- Tier C (CPU): existing behavior documented

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| Build and consumer | The package includes the actual docs and its JS runs from a fresh consumer install | `scripts/package_check.py` and the built browser consumer |

## Parity surface covered

None. Product and setup documentation.

## Deviations

None.

## LLD impact

Packaging documentation records the external consumer check if the use of
README snippets changes the package gate contract.

## User-facing documentation impact

Root and published package READMEs.

## Open questions

None. The operator provided the content boundary.
