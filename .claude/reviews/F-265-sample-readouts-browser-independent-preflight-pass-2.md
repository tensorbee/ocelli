# F265 sample readout browser preflight, pass 2

**0D / 0S / 0N.** The startup accounting defect is closed. Ready for bounded functional execution, without full F265 acceptance.

Reviewed exact repair tree `72e8af3a81329331b43873cfe7dd32473d044e3c` over `ce8859dfab9d78fd3ebe348a630c7bc048eccba1`, and its unchanged readout blob in final `19896d50b5dd1a1707fdfdf4ed7e1f6694f81469`. Path `examples/folder-viewer/tests/browser/waveform-readouts.mjs`, blob `a2a05816a985fccae621d59045ef1ac58c3fc2d7`, SHA256 `065be15d153d2c37eea64525e168878b7fb5358fc5566bde291544b48371cf60`.

The repair settles the real automatic startup load before establishing a request baseline. Each selection checks that the previous input/geometry interval caused no extra request, skips a redundant click when the desired committed file already owns the canvas, and otherwise requires exactly one actual held file-ID request. The final input interval is checked again. This removes timing-dependent total-count assumptions while preserving strict no-refetch discrimination.

All previous fixture bytes, literal coordinate/calibration/readout values and pixel assertions remain unchanged. The earlier independently reviewed skew, nearest-sample, fallback/raw status and padding-gap math therefore remains applicable. No weakened gold or product behavior appears in this delta.

This was immutable source-only review. No browser, tests, builds, acquisitions, source/index edits or delegated work were performed. Existing coordinator runtime/mutation receipts are not recast as my execution.
