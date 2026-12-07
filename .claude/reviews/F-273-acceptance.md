# F-273 acceptance observations

The equipped reference run on source tree
`5953712c43fc174f3a379fc3f0a7eee64da66234` returned direct exit 0.
The private record SHA-256 is
`7b247bf4409546ae5c03e0805b5f5529c1bf69f6e4dd01152489445772f2886f`.
The build, input identity, exact lower-midpoint calibration and all five
workloads verified. Independent review recomputed the trial statistics and
the process sessions. The host was Apple M4 Max with Metal WebGL.
The sampled host conditions are part of the private record.

The public DX operand was the approved manifest-bound TCIA
VAREPOP-APOLLO image, DOI 10.7937/GHKN-MD15. It ran alongside the
approved local inputs. This record retains observation counts and
acceptance facts. Publication remains operator-owned.

| Row | Observed result |
| --- | --- |
| AC1 | Signed 16-bit extremes and interior values matched independently computed full RGBA on the actual WebGL canvas. |
| AC2 | Signed 12-bit and unsigned 16-bit physical controls passed. The unsigned 12-bit DX extension distinguished adjacent values across the sign boundary and ignored unused allocated bits. |
| AC3 | The MONOCHROME1 physical case matched its independently inverted grayscale bytes. |
| AC4 | Positive, negative, fractional, identity and provider-default affine cases matched independent gold. Zero, partial, malformed and nonfinite transforms refused. |
| AC5 | LINEAR produced the expected grayscale. LINEAR_EXACT and SIGMOID returned the fixed selected-route refusal. |
| AC6 | The classic multiframe route used the top-level transform across physical frame changes. Shared and per-frame functional groups refused. |
| AC7 | Present-empty Modality and VOI LUT sequences refused. The actual browser delegate decoded the conflicting populated Modality LUT fixture and the route refused before any affine call. The affine-only twin scaled once. |
| AC8 | PT, RT Dose, color and the other excluded domains refused. The protected browser palette control preserved stock pixels. |
| AC9 | All five selected workloads passed reference admission. Missing DX and failed selections stopped before measurements in the typed controls. |
| AC10 | The exact built reference selected the `dicomfile` registration. Wrong-scheme replay produced no committed success and refused before the comparator. Restoration passed. |
| AC11 | The selected-frame refusal preserved the last valid display. The actual browser test established recovery through ordinary navigation. |
| AC12 | The controller controls retained the existing open and presentation endpoints. Midpoint capture and route qualification occurred before all timed trials. |
| AC13 | Build, binary, manifest, package and staged-source identities verified. Timed observations bind the shown image and retain value-free facts. |
| AC14 | Independently calculated samples, checked extrema and WebGL upload values came from synthetic controls. |
| AC15 | The versioned schema verified the declared asset and route inventory. Historical record reading and strict projection use their separately tested entry points. |
| AC16 | The cleanup and deny controls passed. The equipped output lock was released. The raw precheck captures remain ephemeral. |
| AC17 | The built synthetic context witnessed the delegated options and wrapper fields, one public affine call, shared Float32 view, both flags, the four extrema and unchanged original affine and VOI fields. |
| AC18 | The direct canvas read changed to the expected white bitmap after an ordinary Window action. Canvas dimensions, generation and displayed index stayed fixed, and the paint commit advanced. Other physical cases verified resize and retained frame transitions. |
| AC19 | The actual Core cache exposed one inflight load, duplicate and hit reuse, eviction and a fresh reloaded image. |
| AC20 | Fault injection established that the failed image stayed claimed. A newly decoded object recovered on the same source. |
| AC21 | The synthetic WebGL fixture observed the once-scaled Float32 upload. The equipped result used the recorded Metal WebGL renderer. The Node component control verified the CPU reference refusal. |
| AC22 | The exact source affine controls returned 0, 1, 1 and 0 for original, missing utility, doubled utility and restored. Both mutated physical pixel predicates failed. |
| AC23 | Stock remained the omitted variant, and the build control kept the stack and volume assets byte-identical. Native arithmetic and the comparison definition retained their existing scope. |
| AC24 | Seven metric groups completed, with 42 measured side-condition cells, 167 reference observations and three paired CPU and memory sessions. The informative midpoint passed the unchanged predicate. All 20 scroll trials recorded 150 keys and no blank samples. |
| AC25 | Source and delivery records go through the feature verification profile. Publication and the separate F-223 acceptance dispositions stay operator-owned. |

Synthetic fixtures use the integer representation in DICOM PS3.5 section
8.1.1, the Modality LUT in PS3.3 section C.11.1 and the LINEAR VOI
transform in PS3.3 section C.11.2.1.2.2.
