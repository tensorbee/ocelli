# F-265 independent root parser controls source review, pass 1

Verdict: 0 defects, 0 smaller issues, 0 nitpicks in the nine fixture controls as source. Execution not reviewed or performed here. These controls supplement the permanent suite and do not prove whole-feature acceptance.

Source `/private/tmp/F265-root-shared-parser-controls/diagnostic.test.ts`, SHA-256 `7ad32368dd10351f85a8b53faad56302f31d333fc270965ed9f8760487456a7a`. Compared conceptually with frozen candidate parser treeb9f19e93091256ea6fca686199044f4182bb95ca. This reviewer did not author either the nine controls or the candidate parser.

The wire helper12-22 writes literal WFM1 bytes, UTF8 byte-length padding and LE32 sample patterns independently of production helpers. The declared one-channel2-sample body and all multichannel variants match exact float byte counts. It does not call the parser to generate expected values.

1. LE/multibyte31-36 uses literal1/-2 words and a two-byte micro-sign label, asserting preserved text and sample values.
2. Overflowing JSON frequency37-41 writes raw1e999, explicitly verifies JSON.parse yields Infinity, then demands waveform-frequency. It avoids JSON.stringify converting Infinity to null and changing the intended failure.
3. Final-time42-50 uses fs2e-308, two samples and offset1.5e308. The reciprocal is about5e307 and duration about1e308, both finite, while offset plus final step exceeds the largest finite double. Explicit preconditions prevent an earlier interval failure from impersonating the skew check.
4. Infinity51-54 uses0x7f800000 with padding evidence32767 and requires waveform-calibration. Padding cannot excuse Infinity.
5. NaN55-59 uses0x7fc00000 with raw padding evidence and positive2, then independently parses a valid record. This establishes padding acceptance and following ordinary success. The permanent author's test separately establishes retry after an actual refusal.
6. parseCount60-65 checks absence remains undefined and a present7 is preserved. It intentionally does not cover the candidate's out-of-u32 defect. See the separate parser review D1 for needed permanent upper-bound controls.
7. Channel-major66-73 uses two channels with distinguishable1/-1 and2/-2 groups, mixed uV/mV, and an independent second offset. Re-deinterleaving this record would change the expected vector.
8. Status/raw74-80 requires unchanged1000/7 and literal INVALID\UNCALIBRATED with empty unit. No normalization or status-dependent recalibration can hide in the parser.
9. StrictUTF882-92 corrupts one byte inside a label value, keeping JSON punctuation, framing and required keys intact. A replacement-character decoder would accept the altered label, so this catches the actual strictUTF8 seam that the author's key-corruption negative does not isolate.

Runtime setup remains root-owned: the fixture's relative ./waveform.js import needs to be materialized adjacent to the selected parser using the pinned Vitest resolver, or equivalently mapped without changing its input expectations. The standalone temp directory currently holds only this fixture. An unresolved import would be setup failure, not a semantic RED. No execution result is inferred from this source review, and no package/index/source edits were made.
