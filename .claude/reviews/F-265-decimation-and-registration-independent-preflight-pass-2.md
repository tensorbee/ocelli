# F265 decimation and registration preflight, pass 2

**0D / 0S / 0N.** All three prior browser-control defects are closed. Ready for bounded functional execution, not full F265 acceptance.

Reviewed frozen full tree `19896d50b5dd1a1707fdfdf4ed7e1f6694f81469` over `72e8af3a81329331b43873cfe7dd32473d044e3c`, plus retained registration and General ECG recovery correction from `ce8859dfab9d78fd3ebe348a630c7bc048eccba1`. Sole repair path `examples/folder-viewer/tests/browser/waveform-decimation.mjs`, blob `6b193772277e3b3a490c5858fa8de237c0868279`, SHA256 `f0179bced0cf717ac6dde88b73865a9b40f27d7e53c8bdba562cbcccd0d6d826`.

D1 is closed by removing the redundant click on the single automatically selected series. The browser now waits for its actual committed waveform, preserving exact requests.length1 across normal resize.

D2 is closed by a forwarding observer of the approved full opaque-black background fill. Each full-canvas fill on the real view context begins a new draw group. Every later white stroke is recorded in that group. The assertion selects the current width100 draw, flattens all its strokes in paint order and counts every raw move/line command for total <=200 and <=2 per column. Earlier strokes within that draw cannot be hidden by a final small stroke, and multiple valid stroke batches are allowed. The matching full fill is the existing successful draw's background boundary, not an invented product event or replaced context. Real fill/path/stroke calls are forwarded unchanged.

D3 is closed by explicit column3 ordered x assertions: index30 gives30/1000*100 =3, index35 gives35/1000*100 =3.5. Existing independent y.2h/h and actual bottom-spike/off-spike pixels remain unchanged. This now distinguishes arbitrary extrema assigned somewhere inside column3 from the actual original sample indices.

No fixture, numerical gold, product source or native input changed. The previously reviewed bin registration and General ECG positive correction remain unchanged and clean. The counter observes the real context but does allocate test bookkeeping, which is appropriate functional instrumentation and is not a performance measurement.

No execution, builds, browser acquisition, source/index edits or delegated work were performed. The coordinator's earlier command/spike success followed by request2-vs1 failure remains historical evidence. This source review does not turn that failed run into a pass, and a new actual repaired run is still required.
