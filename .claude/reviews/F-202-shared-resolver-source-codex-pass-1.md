# F-202 shared resolver source review, pass1

Verdict: 1 defect, 2 smells, 0 nitpicks. The defect is in the claimed contradiction fixture. No production behavior regression was identified in the extraction. Repair the fixture and documentation before closing this component review.

## Exact input and scope

Frozen full tree `9f57a3707e4e0f4f06727d14a0e249a7c718fab0`, baseline `e07b664052e5fb960880b30bb2861d7b34d966ed`. Read all five changed source/test files from immutable Git objects, the approved current F-202 Scope9/R8/D4, the original local implementations, MultiframeMetadata resolution, decimal parsing and the prior viewport narrowing helper. No live worktree content was used as a review input.

| Path | Frozen blob |
|---|---|
| `crates/ocelli-dicom/src/frame_presentation.rs` | `d9ec16f9540789b755022685d4e6f44feb97e997` |
| `crates/ocelli-dicom/src/lib.rs` | `61ea44eab6e25523517296562c6cf514ea6599fe` |
| `crates/ocelli-dicom/tests/frame_presentation.rs` | `d119a44c2f5fd17a2c8210d1245dbe5d4b0a7332` |
| `examples/folder-viewer/src/preview.rs` | `0a755b22ecf9c4315f00570b8789ba034986d7c1` |
| `examples/folder-viewer/src/value.rs` | `e12d02efc1182752c6749a2a882299abfc35767b` |

## D1: The named contradiction fixture has no contradictory top-level attributes

`crates/ocelli-dicom/tests/frame_presentation.rs:141-155`, used by `per_frame_rescale_and_windows_beat_a_contradicting_top_level` at180, calls `enhanced(...)` directly and returns it. That helper supplies Number of Frames and functional groups only. There is no top-level Rescale Slope3, Rescale Intercept0, Window Center or Window Width. The fixture's own specification and the handoff claim those contradictory values are encoded.

Consequence: this specific AC32-class test proves reading of per-frame attributes against absence, not their precedence against a present contradictory fallback. A regression that incorrectly prefers top-level window values when present can still pass this entire new test file, because neither this fixture nor the separate window precedence fixture supplies a top-level window pair. The latter does supply top-level rescale5/50 and correctly covers that narrower rescale precedence case. Preserve that valid evidence.

Repair: populate the declared wrong top-level slope/intercept and a deliberately wrong top-level window pair in the contradiction instance. Assert their actual presence/values independently before querying the resolver. Keep both frames' current independently specified per-frame expectations and rerun a targeted precedence negative. The mutation must fail a named expected-value assertion with the conflicting top-level attributes actually present, rather than succeed merely by turning all grouped attributes into absence. Do not replace the existing precedence ladder or claim decode/browser AC32 completion from this component.

This finding is established by complete source inspection of the fixture and builder. No native test or translated resolver was executed by this reviewer.

## S1: The deliberate cast justification falsely makes overflow unreachable

`crates/ocelli-dicom/src/frame_presentation.rs:58-63` correctly says finite f64 narrowing can produce signed infinity, then claims the decimal grammar makes that refusal path unreachable from text. `parse_decimal_string` accepts finite f64 DS values, not only f32-representable ones. `3.5E38` is a valid six-byte DS, finite as f64 and larger than the finite f32 range. Both decimal resolvers reach their explicit nonfinite-result refusal on that input.

Repair the comment to say the input is finite f64 but f32 overflow remains reachable and is explicitly refused as Attribute. Preserve the checked narrowing and local allow scope. The old preview helper intended the same narrowing/refusal behavior, so this is not a request to change runtime policy.

## S2: Public error documentation misclassifies numeric overflow

The enum documentation at `frame_presentation.rs:35-37` and `frame_rescale` error documentation around259-263 promise Window for values past the finite range. In fact `resolved_decimals` and `decimal_slots` return Attribute for parse failures or nonfinite narrowed values, before `frame_rescale` can reach its finite check. This also preserves the original preview behavior. A caller using the new public vocabulary should not be told to expect Window for a readable finite-f64 DS whose f32 result overflows.

Repair the public docs to distinguish unusable/unrepresentable numeric attributes from a readable half rescale pair or unknown function code. Keep the original caller mapping. The finite branch inside `frame_rescale` is defensive and does not establish a reachable Window overflow classification through its current resolvers.

## Verified source contracts

The extraction retains one private `resolve_element` and delegates to the unchanged `MultiframeMetadata::resolve` with `TopLevelFallback::Allowed`. Resolution remains per-frame, then shared, then permitted top-level, including structural refusal behavior of the underlying resolver. Presence observes an actual zero-length element as present. Slot readers retain empty positions, while decimal-list readers skip empty parts. Text uses the first nonempty token. Malformed/nontext values and structural failures retain Attribute. Missing rescale remains1/0, a half pair remains Window and missing function remains LINEAR, with exactly LINEAR/LINEAR_EXACT/SIGMOID accepted. Sequence presence remains a separate policy question rather than being approximated by identity.

The preview rewiring preserves center-before-width error order, auto-window fallback, pair-length and selected-slot validation, function overrides, explicit-index policy and the separate Modality/VOI LUT refusals. `first_usable_window_index` matches the removed local default-search predicate and the local caller still validates the chosen slot. Value-unit resolution now reaches the shared text function and retains its PreviewError conversion. `open_frame` remains unchanged and the agreement fixture is correctly restricted to complete groups without sequence or empty-slot policy differences.

The deliberate `f64 as f32` at65-66 is justified for parsed finite input as the intended ties-to-even binary32 narrowing. The prior viewport helper handles sign, normal and subnormal rounding and overflow explicitly, and the extraction retains subsequent finiteness checks. Signed zero and underflow remain meaningful values. This is a source-level cast review, not a claim that the coordinator's additional unmerged narrowing regression has been independently approved or executed. That separate test is outside this frozen tree.

The tests use synthetic metadata and independent literal expected attributes. Their byte writer does not call the resolver to manufacture expected results. The open_frame agreement test compares both implementations with explicit expected pairs/functions, avoiding equality-only agreement. Its metadata-only fixture is not claimed as decoded pixel acceptance. The missing conflicting fallback in D1 is material despite these useful controls.

## Evidence and limits

Inspected GLM's actual mutation logs: the wrong resolver mutation has nine semantic failures after compilation, and LINEAR-to-LINEAR_EXACT has two semantic expected-value failures after compilation. The former log also shows unused frame/group arguments and empty/default outputs on missing top-level attributes. Thus it is broader than a precise precedence-only mutation and cannot fill D1's missing window-conflict stimulus. The latter control directly exercises its stated function drift. These are producer-executed observations, not reviewer executions.

GLM reports11 resolver tests,24 value tests and both crate checks/clippy passing. Its preview suite is149 passing and3 failing. The coordinator reports the same three failures on untouched baseline e07b and has assigned their investigation separately. They are not silently treated as green or as newly caused by this extraction.

No Cargo, browser, guard, security check, probe, encoding, timing, memory or measurement acquisition was executed here. No source, index or tracked record was changed. This is a bounded slice1 source review, not full F-202 acceptance or authority to merge. Later remote-route byte tests, resident-frame facts, browser evidence, fresh artifacts and outstanding external acceptance remain separate.
