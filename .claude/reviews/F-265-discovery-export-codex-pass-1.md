# F-265 discovery/export component independent review, pass1

Root-authored frozen full tree **d48d989be40c2820daccb5ad8fceb402c3565fc1** over clean native writerda147746dbe37b488c23b23ba0c5d076c2f1e035, worktree `/private/tmp/ocelli-s48-f265-glm`. Read immutable exact four-file delta and existing providers/closure logic against Scope3 public entrypoint and Scope4 inspect flag. Reviewer did not author this change. No execution, tests, native/browser/GPU, measurements, security work, product/index edits, GLM or subagents by this reviewer.

**0 defects, 0 smaller issues, 0 nitpicks** within the bounded discovery/export component. This supplies source review, not HTTP/local-page/remote integration or whole-feature acceptance.

## Existing API export and runtime closure

index.ts re-exports the already reviewed parser/error/count, default view, preparation/draw, extrema/grid and numeric readout/object-caliper functions. Type exports are the existing WaveformErrorCode, Channel, GridPx, Header and View. No new implementation, alias API, test helper, pixel provider or dependency is introduced. Function/type names match the actual leaf declarations. The private caliper point/context/preparation internals are not newly re-exported.

waveform.ts has no runtime imports, so making it reachable from index adds exactly the waveform leaf to the existing library closure. serve.rs adds that same basename once to LIBRARY_FILES. The existing closure checker follows multiline runtime re-export statements and ignores type-only exports, so this syntax is within its actual supported forms. Leaf initialization uses ordinary JS constants/WeakMap/classes rather than a main-thread document/canvas side effect, retaining suitability for the planned direct render-worker import. No package, manifest, lock or transitive runtime edge changes.

The leaf edit is commentary only: stale wording that the public export/serving closure remained deferred is replaced with the exact newly implemented state, while producer/viewer routing remains explicitly separate. Parser, renderer/readout and preparation ownership executable bytes are unchanged.

## Metadata discovery provider and consumers

InspectParts::new adds one boolean JSON field using the existing is_waveform_storage provider on existing optional_text SOP Class extraction. It does not call read_waveform, require image pixels, infer support from waveform content or change drawable/monochrome policy. The shared provider is the exact reviewed16-class set. it is deliberately broader than the five admitted display classes and excludes Ultrasound Waveform Storage601.5.

The added test writes actual synthetic Part10 bytes and reparses them through inspect_json. Metadata-only General ECG9.1.2 must be true even with no waveform payload, reviewed but display-excluded9.1.4 must also be true, excluded Ultrasound601.5 false and ordinary CT false. All assert monochromefalse. This rejects both an image-payload prerequisite and replacing discovery with the five-class reader admission list. It is not a waveform decode/draw test. dicom-object serialization supplies proper UI framing/padding rather than hand-writing an odd-length Meta UID.

Missing/unreadable class text falls back tofalse. The existing inspect optional_text normalization removes metadata spaces/trailingNUL padding before exact provider membership, so ordinary padded known UIDs work and arbitrary unknown strings are not prefix-admitted by this delta. That helper is intentionally tolerant metadata extraction, not a new strict UI/VR/VM validator or a guarantee that the later reader accepts a malformed instance. A true flag routes a candidate class, not calibration/payload readiness. Later HTTP/source refusal remains authoritative and must not treat the flag as admission proof.

No additional parse or full-sample copy is introduced by the classification field. The inspect test contains no patient or waveform/pixel payload and makes no claim that discovery itself validates a complete DICOM CIOD. Existing non-waveform inspect fields retain their original code, with only a new comma-separated boolean inserted in the JSON object.

## Evidence and remaining obligations

Root reports npm build, typecheck and108 waveform units own0. Filtered native inspect and serving-closure checks were compiling at assignment. No unfiltered folder-lib result is claimed, and no receipt here substitutes for root's actual closure execution. This reviewer ran neither JS nor native checks. Final runtime graph/module-serving claims require that direct filtered proof and the normal feature verification at integration.

The exact delta is preview.rs, serve.rs, index.ts and comment-only waveform.ts. No POST /waveform route, BodyCharge/inflight/held-file policy, local viewer selection/control lifecycle, remote stage/render routing, actual browser pixels or final artifacts are implemented by this component. Native writer and reviewed leaf APIs are exposed, not feature-completed. Root owns next HTTP implementation and final acceptance.

Immutable SHA256 values:

- `examples/folder-viewer/src/preview.rs`: `01d7d21ac94082e80b0173786aaf7e6f0cd6fa262eb4f682f58b112bf5a3a5e5`.
- `examples/folder-viewer/src/serve.rs`: `ef48cec7bbff32faef870bf5e40beaf5ce3a8fe064c684976c3659e9d286041d`.
- `packages/core/src/index.ts`: `82928bfed52ec4bd3be8a5fe76faa0891b44368d0e537ca60ea25c0c520184f2`.
- `packages/core/src/waveform.ts`: `c544ac7d3fa9596e85c32094d18ca3861ce9106359416929d67ec21af3ac06bb`.
