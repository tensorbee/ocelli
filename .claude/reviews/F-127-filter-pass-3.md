# F-127 review, pass 3

**Reviewed** staged tree `8c8a36295579be9107341cbfa187e8f737ecbb02`
against `094e6ba143097e3a9e5877892cef8d56f56cfef5`. The index matched
before and after the checks. Initially no unstaged differences.
The author then edited one test as described below. This report is
outside the reviewed tree.

**Author / reviewer** Codex lead / review3. I wrote no implementation.

**Result** 2 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1 to AC3 cover a nonuniform median with one excluded neighbour and
sharpen clipping before blending. AC5 to AC8 cover remote display over
retained local state and changed-file precedence during activation,
adjustment and Off. The test input uses grey bytes under the
[PS3.3 C.11.2 LINEAR rule](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.11.2.html)
at 128/256. The neighbourhood and blend are viewer policy.

## Evidence

Darwin arm64, Node 24.13.0 and rustc 1.97.1.

| Command and selection | Input | When | Exit and observation |
|---|---|---|---|
| git diff --cached --quiet against supplied tree and git diff --cached --check | Pinned index | Now | 0 each |
| npx vitest run on page-remote, page-seg-edit and page-video | Staged tests and page | Now | 1, 302 passed and one failed in D1 |
| Same Vitest command | Unstaged page-remote.test.ts blob b4c444a613670bdd71b95eb1b0f230f389fcda4d only | Now | 0, 303 passed |
| rustc --edition 2024 --test in isolated temporary directories | Pinned Filter, validate, filter_cpu, three compute tests and one independent case. Removed error derives and adapted imports for standalone compilation | Now | Original 0, median mutation 101, restored 0 |
| node --input-type=module with staged pumpMain, ensureFile, changedError, showFault and faultShown in a VM | Synthetic changed file, mocked DOM and fetch and paint collaborators | Now | 0, all three transitions hid the stage and cleared paintedImage, then accepted a usable source and rolled back a separate refused change |
| node --test examples/folder-viewer/tests/browser/filter-case-receipts.test.mjs | Route, frame and run validation | Now | 0, one passed |
| Native preview, Metal and release viewer | Author handoff | Prior | Author reports passes, no independent hardware run here |

## Defects

### D1, the remote corner test supplies no owner

At `examples/folder-viewer/src/page-remote.test.ts:1037`, ownedHarness
sets remoteDisplayed without a matching remote image owner. The actual
page at line 11862 requires a remote image for the bottom-right
presentation notice. The test expected a visible empty corner and got
a hidden one. This breaks the existing remote isolation suite under
AC8. The author's separate correction supplied sourceKind 0 and kept
the original expectations. It passed in the rerun above.

### D2, the median fixtures accept the wrong rank

At `crates/ocelli-render/src/filter.rs:120`, selecting sorted index 3
instead of 4 passed all three staged CPU filter tests. The independent
case caught 88 instead of 95. The staged device test at
`crates/ocelli-compute/tests/gpu.rs:407` also uses an impulse whose
two ranks coincide. HLD 27.2 and the microscope mutation check require
coverage that detects a wrong answer. This is a test gap. The production
median uses the correct rank.

Exercise both CPU and device implementations at 75 percent with
row-major words 20, 30, 40, 50, 200, 60, 70, 80, 511. Substituting the
centre for the excluded last word makes the median 60. Blend with
200 to get 95. The excluded texel retains 255.

## Smells

None.

## Nitpicks

None.

## Verified clean

Pass 2 D1's new tile and waveform cases passed on the original index,
including the remote corner and padding refusal followed by recovery.
For D2 the VM checked Smooth over Off, Off over Smooth and Smooth 25
over Smooth 100. FileChanged won over rollback each time. The earlier
segmentation and presentation checks passed. The independent sharpen
case drew 248 from an isolated 240 at half strength. README, Use and
More scope the controls to monochrome stacks with a remote padding
restriction. The catalogue keeps GPU viewer routes unmeasured.

## Limitations and handoff

No GPU, browser, corpus or Wasm rebuild in this review. The VM checks
observe page state and synthetic DOM sinks. Stage the fixture correction
and the added rank controls and review the new tree independently.
