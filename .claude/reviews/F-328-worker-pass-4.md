# F-328 worker review, pass 4

**Reviewed**: `5db390fa4a085ac5b204c73df66dce1a64b17244`
**Author / reviewer**: Codex sprint implementer and independent Codex reviewer `/root/pet_review`.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1 to AC3 and AC5. Follow the per-frame PT marker across cold decode,
cache write, resident show and resize. Check that RGB rejects the linear
selection even when the staged marker is present. The active viewport
should recover its previous presentation after a failed transition and
still accept a valid retry at the new size.

## Evidence

| Check | Source | Execution | Observation |
|-------|--------|-----------|-------------|
| Worker and public consumer suites | Staged source and isolated package builds | Feature implementation | 228 tests passed |
| Built-Wasm boundary and CPU canvas suites | Generated binding and real OffscreenCanvas runner | Feature implementation | 27 boundary tests and the canvas runner passed |
| Exact source review | Staged diff | Independent pass 4 | Checked recovery, opt-in identity, cache behavior and documentation |

## Verified clean

The staged changes keep interpolation per view and obtain modality from
the staged frame. The opt-in control does not replace the default path.
A marked RGB frame remains a full-DPR nearest-neighbour frame. The
recovery path retains the presented frame's identity and readback.

## Limitations and handoff

Target-app observations and package installation checks belong to
feature acceptance. The whole-corpus comparison belongs to integrated
sprint verification.
