# F-133 review, pass 2

**Reviewed**: Staged tree `54321842e62bc1fe18a4138fa47d408fbfaf7370` on
`sprint/s63` over `8d46b46cf6262e9dfbe97d13559a7992fea4e53a`.
Relative to the first review tree `d29bc5368edef3f601fcb3a44ab8aa5e0efb12f9`,
the index adds the pass 1 record and changes the wasm pin and size checker
and its tests.
**Author / reviewer**: Codex sprint lead / independent Codex subagent f133_review.
**Result**: 0 defects, 0 smells, 0 nitpicks on the reviewed tree.

## Acceptance challenged

AC3 to AC5 use the named worker entry point. The wasm gate also checks
the generated volume package's closed function export list. That check
must admit the new function by exact name and continue requiring the
existing inference functions. The generated TypeScript declaration
takes three numeric identifiers, then XYZ origin and extent as
`Uint32Array`, and returns `VolumeGpuTensor`. The generated JavaScript
exports the same function.

The reviewer ran the checker against the generated package, then used
the prior manifest in memory against the same files to reproduce the
floor refusal. An amended copy of the generated declaration omitting
`packVolumeGpuTensor` produced the exact missing-name refusal. A separate
copy with an unexpected name that begins with `packVolumeGpuTensor`
produced the exact undeclared-name refusal. The complete manifest adds
one unique name. The checker and the pixel getter prohibitions are
unchanged.

## Evidence

| Command / selected cases | Source and input identity | Execution | Exit and observation |
|--------------------------|---------------------------|-----------|----------------------|
| Compare staged and working content to the pinned tree, check staged whitespace and inspect the generated declaration and glue | Pinned staged tree and `crates/ocelli-wasm/pkg-volume/ocelli_wasm.{d.ts,js}` | Reviewer, current pass | Exit 0. The declaration and glue each name the new export |
| Four focused `WasmPaths` tests selected with `python3 -B scripts/tests/test_pin_and_size_check.py` | Exact export set, three missing-name subtests, undeclared export and known pixel getter | Reviewer, current pass | Four tests passed, including all three missing-name subtests |
| Direct Python `check_volume_exports` with generated files and isolated declaration variants | Original copy, prior manifest, removed export and added lookalike | Reviewer, current pass | Exit 0. The intact package passes and each incorrect variant produces its named refusal |
| Pin and size unit suite and real generated package check | `/private/tmp/ocelli-s63-f133-export-tests.log` and `/private/tmp/ocelli-s63-f133-export-gate.log` | Sprint lead, prior recheck | 127 tests passed. The package check accepted the closed surface and size budgets |

## Defects

The previous tree left `packVolumeGpuTensor` out of the named manifest.
The wasm gate flagged the generated declaration at lines 10542 to 10543
of `/private/tmp/ocelli-s63-f133-reviewed.floor.log`. The manifest now
includes the declaration at `scripts/pin_and_size_check.py:1031` and
the missing-name test exercises it at
`scripts/tests/test_pin_and_size_check.py:1564`. No defects remain in
the reviewed repair.

## Smells

None found.

## Nitpicks

None found.

## Verified clean

The repair adds only the new function to the declared surface. The
permanent test removes each inference export independently. The adjacent
undeclared-name and pixel getter controls still pass. The staged product
code, model fixtures and runtime test code remain identical to pass 1.

## Limitations and handoff

This pass verifies the export manifest and its regression cases using
the existing generated wasm package. The sprint lead owns the full
feature recheck and verification of the final staged union.
