# S54 Linux implementation handoff

This records the instructions and baseline evidence for the original
Linux handoff. For current story status and outstanding qualification,
see the [current sprint record](../sprints/CURRENT_SPRINT.md).

Run the remaining S54 work on the same equipped Linux workstation used for
S53.1 F-322 and F-325. The operator moved development to Linux, added a
Rust/Wasm replacement for Ocelli's dcmjs use and moved Windows to S54.1.

## Start from the bundled tree

Use a clean Ocelli clone on the equipped S53.1 Linux workstation. If
`origin/sprint/s54` contains this runbook, fetch and check out that branch.
For a bundle transfer, fetch origin main, verify
`ocelli-s54-linux.bundle`, then import its `refs/heads/sprint/s54` into a
local handoff ref.

```bash
git fetch origin main
git bundle verify /path/to/ocelli-s54-linux.bundle
git fetch /path/to/ocelli-s54-linux.bundle refs/heads/sprint/s54:refs/heads/handoff/s54-linux
git switch -c sprint/s54 handoff/s54-linux
```

The last line assumes no existing local S54 branch. Preserve existing work
and use a separate clone or a clean fast-forward when needed. The bundle
requires S53.1 closure commit `2f9a4f17b817f69b8021460d4b1f475a2c005ec9`.

Read `AGENTS.md`, `CLAUDE.md`, `.claude/WORKFLOW.md`,
`docs/sprints/CURRENT_SPRINT.md` and the S54 designs. Run `$run-sprint --max-workers 2` on
this Linux S54 branch. Initialise the local sprint workflow from the
bundled allocation. If there is older local S54 state, reconcile it against
the design changes before resuming and preserve any existing receipts. The
Mac recorded no feature completions or sprint verification.

## Equipped Linux preflight

Check installed versions and install anything missing using the documented
Linux setup. Confirm pinned Rust, the wasm32 target, compiler/linker,
Node/npm, pinned uv, Python, wasm-pack, cargo-deny, FFmpeg where required,
Playwright Chromium, Git hooks and enough disk space for release builds.
Confirm the approved Chrome version and real WebGPU/Tier A and WebGL2/Tier B
adapters. The S53.1 Linux receipt used Chrome 159.0.8154.107. Check the exact
current version and report any required qualification. Run
`python3 scripts/corpus_check.py` using the approved local corpus.
Keep source data off Git and out of logs and receipts.

## Run up to two DeepSeek lanes

Assign one lane to own the F-330 product changes. Use the second for
independent acceptance design and review, or a separate sprint story with
a disjoint write set. Keep one writer per file and worktree. Coordinate
package metadata and shared ledger edits with the lead. Serialize equipped
GPU checks. Send no patient data to either lane.

## Remaining S54 work

- **F-330, Rust/Wasm DICOM document support.** Finish the design probe before
  implementation. Preserve synchronous public document operations, or
  present measured initialization alternatives for an operator decision.
  Approve the scoped HLD D10 deviation with the design. Port TID 1500,
  TID 2010 Key Objects and Secondary Capture through existing Rust DICOM
  machinery. Preserve previously written object interoperability and prove
  the real packed Core/React consumer no longer resolves dcmjs or adm-zip.
- **F-329, dependency remediation.** The baselines below are available.
  Complete the final consumer audit after F-330. Prioritise critical and
  high issues, including Vite and cross-spawn, and verify the RustSec
  serde_json findings against the actual lock. Audit every declared graph,
  including the separate reference lock. The later Rust/Wasm replacement
  supersedes the planned intermediate dcmjs 1.1.1 upgrade for the product.
- **F-311, Linux hardware video.** Follow the [F-311 handoff](f311-linux-native-video-handoff.md)
  and approved design. Probe actual VA-API H.264 and HEVC hardware decode
  on the workstation before committing to the provider. If evidence shows
  the existing decoder ABI cannot handle delayed or reordered output, the
  operator allows a bounded internal change. Record any Mac regression
  evidence then needed because of a shared ABI change. Deliver the four
  Linux native Scrubber receipts and the exact release artifact identity.
- **F-121 then F-122, volume rendering.** Implement serially because they
  share ray uniforms, shader and pipeline. F-122 adds a dedicated 3D Depth
  control and predicts candidates along its signed depth axis. Plain wheel
  zoom remains. Budget 3D atlas/indirection storage and preserve visible
  image and pin ownership under pressure.

## Follow-up sprints

- **F-312** was carried into **Windows-only S54.1**. Its Windows draft and
  milestone are in the bundle.
- **F-328, Mac S54.2 after Windows S54.1.** Keep the target app read-only.
  Move the tested PET smoothing patch into
  the Ocelli package and verify the shipped entry point against approved
  anonymised PT, CT and MR inputs. Include PT cine, masking alignment,
  fit/pan/zoom, and include the target's two-pane Assurance route in that product comparison.

## Evidence available from the Mac

- The approved corpus verified 145 entries at S54 preflight.
- At design commit `b541a721`, the five baseline DICOM document suites ran
  **138 passing tests**. Selections were
  `packages/core/src/{tid1500,tid1500-groups,tid2010,secondary-capture}.test.ts`
  and `examples/folder-viewer/src/mark-documents.test.ts`.
- At the same baseline, root npm reported 17 total dependency findings
  (2 critical, 4 high, 11 moderate). The independent oracle reported
  14 (3 high and 11 moderate), and bench reported zero. Locked uv audits
  reported zero on arm64 macOS and x86-64 Linux. Refresh each on the current
  Linux tree. Keep RustSec scan, license evidence, exact audit versions and
  any feed failures distinct from a clean result.
- All three published Ocelli packages resolved at 0.1.1 in a clean npm
  consumer. The intermediate dcmjs 1.1.1 graph probe is historical.
  Audit the actually packed post-F-330 consumer before claiming remediation.

Use the normal per-feature review and verification records. Coordinate
shared package and viewer edits and serialize GPU jobs. After every story
is completed or explicitly carried, stage the final tree, run the equipped
sprint gate and independent review loop, and follow the workflow's single
push rule. The operator owns the close-sprint command. Package publication
is a separate workflow.
