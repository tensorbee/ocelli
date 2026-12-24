# F-135 microscope review, pass 3

**Reviewed**: staged tree e725764f820855f5a5d0fc449d533182ca430e29. Product baseline 492b8c01634c9a16b358285460e37612dfb568bb.
**Author / reviewer**: Codex root implementation / independent Codex reviewer f135_review.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC3 through the page's existing worker-trap regression with an in-flight
prompted export. Reset must clear its flight so a callback belonging to an
old worker cannot commit. AC5 through the release module's generated
bindings and the checker's exact release export inventory.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| git diff --exit-code across product sources and staged tree check | Pass 2 versus pass 3 | Executed now | 0. Only the prior report, page test fixture and two surface-check files differ |
| python unittest discover with volume_bindings filter | Staged binding checker and unit cases | Executed now | 0. All 13 selected tests passed |
| Scratch generated-package check | Copied current release volume bindings and JS glue | Executed now | 0. Baseline accepted, getImageData and readPixels each refused by name, removing only exportPromptLabelmap refused by that name |
| vitest run examples/folder-viewer/src/page-volume.test.ts | Staged test harness and current page bodies | Executed now | 0. One file and 138 tests passed, including the in-flight export reset check |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

The generated-surface gate adds the single document export name. Its exact
allowlist, explicit raw pixel getters and render-only binding refusals
remain enforced. The copied release surface agrees with the gate. The
page test now supplies the new flight and status globals and exercises
the production trap with an export in flight. The repaired export,
compression history and residency behavior reviewed on pass 2 have no
product-code changes in this pass.

## Limitations and handoff

This pass covers the feature-stage gate remediation and includes no new
GPU or browser run. The author owns exact-tree feature verification and
the consolidated sprint gates.
