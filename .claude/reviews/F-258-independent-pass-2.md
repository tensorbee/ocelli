# F-258 review, pass 2

**Reviewed**: `1b1784e0b5538713ea22573e22955d4658a89b28`
**Author / reviewer**: Codex implementation and independent reviewer qual_review
**Result**: 0 defects, 0 smells, 0 nitpicks

The reviewer recomputed the exact staged source tree and checked
the native, Core and Chromium receipts. The latest test fixes launch
an independently owned page, match the selected reopened SC to its
native preview, and use the native VOI response as the physical
canvas witness. The independent DICOM reader verifies the stored
capture bytes and exact raster dimensions before that reopen.

- A local GSPS capture carries the exact representable dimensionless
  pixel aspect in vertical then horizontal order. The fixture's
  downloaded pixels stay `255,170,85,0` at two by two. The reopened
  viewport uses the two-to-one aspect for display fit and carries no
  patient calibration. A valid but unrepresentable ratio stays visible
  and refuses capture. The ordinary settled canvas path keeps its
  existing export metadata when display resampling already owns shape.
- A successfully published remote stack retires the applied GSPS and
  aborts a held local preview. A failed remote startup keeps the local
  state. Show local restores the exact base bitmap, a delayed preview
  cannot restore the old overlay, and a fresh GSPS can apply.
- Use, More and the API and ingest topics describe the observed scope.

Native GSPS, browser GSPS and remote lifecycle capture each recorded
direct zero under `green.3XikOPwS`. The preserved old viewer failed the
missing ratio and held overlay assertions in `red.hNdTU3xs`.
Both are under `F-258-GSPS-residency-aspect.NBakEoSh` in the worker's
scratch evidence. The full feature profile, standing browser gate,
quiet AC8 and integration remain open.

The first feature floor passed 28 gates and failed two test harness
checks. The static native guard expected the former aspect expression.
The extracted frontend preview fixture had omitted the new actual
ratio validator. The independent follow-up cleared these two test-only
changes at `02dce623af27d752886902fefdaa8e479cd501c4`. The Rust test
checks both axes and their ordinary spacing fallbacks. The frontend
test loads the actual validator, with its existing assertions intact.
The named native test and all 75 frontend cases returned zero.
The original profile's approved corpus gate also returned zero.
