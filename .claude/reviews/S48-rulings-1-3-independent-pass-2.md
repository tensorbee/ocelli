# Review pass 2 of rulings 1, 2, 5 and 7 (code tree 9fff1f81 to f74307ae, records 2026-11-20 sections)

Ran: decode_graph_check.py (OK). All 21 decode-graph probes and the 3 forget probes through guard_probe --profile floor --only: each red for its declared reason, each control green. Live decode walk against DECODE_ALLOWED: 95 = 95, nothing extra and nothing missing. DECODE_PACKAGE against the real render walk: it finds wgpu, wgpu-core, wgpu-core-deps-wasm, wgpu-hal, wgpu-naga-bridge, wgpu-types, naga, ocelli-render and ocelli-viewport. Against synthetic lines it has no false hit on naga-oil, something-wgpu or ocelli-rendering. With DECODE_ALLOWED emptied in-process, the parser-alone and codec-alone controls go red. The real manifest (tier-b-probe = ["render-worker"]) passes the nested-worker refusal. forgetProblems accepts 410 and the exact LATE_ABORT and refuses ERR_FAILED, "without a reason", null and "410". The B tag 2.25.2262.* and series 2.25.2262.0 never contain the bytes 2.25.2263., and the shared implementation UID 2.25.226 does not either, so counting from phase "b" cannot count B's posts.

## Pass 1 findings
1. Re-posts counted only after release: FIXED (forget.mjs:290 `phase === "a"`). See S2 and S5 for what is still unproven.
2. D-35 "Landed": FIXED (Planned). New contradiction in the same cell, see S3.
3. Decode bound relative to render: FIXED. The full 95-name set is pinned and `wgpu(?:-[a-z]+)*` and ocelli-viewport are refused. Residue in D-35 column 3, see N5.
4. Worker feature named from outside its route: FIXED (decode_graph_check.py:226). Probe added.
5. Tautological controls: FIXED for unpinned-crate and renderer. The new wgpu-crate control also uses the codec. render-dicom-crate and still-links keep js-sys and ocelli-cache, which is acceptable because those probes test the render and wgpu branches.
6. Stale comments in decode_graph_check.py: FIXED.
7. Stale Cargo.toml comments for codec, pixel and dicom: FIXED. One sibling remains, see N1.
8. Left-folder 410 unprobed: FIXED in limit and runbook.
9. Control count: FIXED (no number).
10. "-e normal" and 2,204,330: FIXED. The figure is cited as the ruling's own.
11. spec missing D-35/F-202: FIXED. Line width, see N2.
12. Runbook churn: accepted by the coordinator, not re-judged.

## New findings

D1. **Defect.** ci/guard-probe-budget.json:294 `"decode-graph": 37`. The pass 2 fix adds a refusal site at decode_graph_check.py:227 (`feature {name} enables {entry} from outside its route`). `guard_census.py` now prints "catalogue entry `decode-graph` grew from 37 refusal site(s) to 38 ... re-record in this diff". The census is red for an entry these rulings own. The run record's `sprint_close_census_debt` ("Not from rulings 1 and 2") is false for decode-graph. Fix: re-record entry_sites in this patch so 37 to 38 shows in the diff.

D2. **Defect.** docs/sprints/CURRENT_SPRINT.md:350 (section "Coordination continuation, operator rulings, 2026-11-20"): "the decode graph to 57 pinned package names". 57 was pass 1's decode-minus-render set. DECODE_ALLOWED holds 95, the F-202 amendment says 95, and the live walk has 95. The S48-run.json `ruling_2_decode_gate` also still says "57 measured names", "19 red 9 controls green" and "D-35 status Landed", all superseded. Fix: say 95 (or drop the count, per the CLAUDE.md rule about counts in prose) and update the run record.

S1. **Smell.** examples/folder-viewer/tests/browser/forget.mjs:296-305 with :98. `requestfailed` overwrites a status the `response` handler already recorded. Before the ruling the failure text was always refused, so the overwrite did no harm. Now LATE_ABORT is accepted. Scenario: after `held.continue()`, the server wrongly answers 200 with A's preview (the regression this case exists to catch). The response event sets lateStatus = 200, then the page aborts the body read and requestfailed sets it to "failed net::ERR_ABORTED". The check passes. The ruling and the F-226 amendment both say the abort happens at the folder change, "rather than reaching the process", but nothing checks the timing. Fix: accept LATE_ABORT only when no response was recorded and the failure fired while `phase === "b"`, for example by recording `failedPhase` and never letting a failure replace a numeric status.

S2. **Smell.** .claude/plans/F-226-design.md, "Lead amendment on the late case, 2026-11-20", last sentence. "The suite passed on the composition tree with the late case answered by the abort and 0 posts of A after B opened." The recorded pass (S48-run.json `rulings_progress_20261120`, composition 6effef23) ran pass 1's code, which counted only from `released`. The phase "b" window the same paragraph describes has not been run in a browser. The same paragraph also says "Once F-280's trial abort controller landed". F-280 is `pending`, and every run record attributes this abort to F-202 ("late red by F-202 abort"). Fix: re-run forget.mjs on f74307ae or later and cite that receipt, and name the right story.

S3. **Smell.** docs/hld/DEVIATIONS.md:52, D-35 first cell. It now says "The decode check was pinned on 2026-11-20 ..." and then, in the present tense, "F-110's guard in scripts/decode_graph_check.py refuses any dependency on the decode-worker feature". The tree no longer does that. Fix: put the second sentence in the past ("refused, until the 2026-11-20 pin").

S4. **Smell.** scripts/guards/catalogue.py:17640-17655, CONSTANTS. DECODE_ALLOWED and DECODE_FEATURES are the allowlists this ruling rests on, and neither is a declared Constant. WASM_FEATURES and NATIVE_FEATURES in the same file are. Census section c exists for this case: adding one name such as `tokio` to DECODE_ALLOWED leaves every probe green, because the probes use left-pad and the regex-caught wgpu-core. VIDEO_ALLOWED has the same gap, which predates this patch. Fix: add Constant rows for DECODE_ALLOWED and DECODE_FEATURES (tunable false) and record their digests.

S5. **Smell.** forget.mjs:291-292. Zero re-posts is now the only proof that A is not revived under the abort branch, and it rests on `request.postDataBuffer()` for a `fetch` whose body is an `<input>` File (page.html:4433). Chromium often exposes no post data for a file-backed Blob body. In that case `body` is null and reposts is always 0. No browser run has ever counted a positive re-post, and the probe mutates only forgetProblems. I could not run a browser to measure this. Fix: one browser control that makes the page re-post A and requires reposts >= 1, or count by the X-Ocelli-File id of /file replies (as collectIds does) instead of body bytes.

N1. **Nit.** crates/ocelli-wasm/Cargo.toml:203-207 (serde, serde_json): "`decode-worker` links neither". The decode graph now names serde and serde_json transitively, and both are in DECODE_ALLOWED. "enables neither" is what is true.

N2. **Nit.** Over-wide lines introduced by the patch: catalogue.py:16860 (114 columns, forget `refuses`) and Cargo.toml:198 (108). The surrounding wrap is 79.

N3. **Nit.** CURRENT_SPRINT.md:155, F-246 carry. It drops "on an idle host" from the recorded ruling ("the six-measurement baseline taken first on an idle host"). The digest 54755826 matches the staged plan, and the six measurements match the plan's Approach step 1.

N4. **Nit.** .claude/plans/F-263-design.md, "Phase 1 close, 2026-11-20". It lists four open rows. It does not say that the earlier 2026-11-20 amendment's other open items still stand: the P1-AC14 deferral, P1-AC4's unrun LivewireScissors node comparison and the SIGMOID browser half. A reader of the close could take them as closed. Fix: one sentence saying they still stand. Also, no F-283 artefact yet names the four carried rows. The ruling defers that to completion, so this is noted only.

N5. **Nit.** DEVIATIONS.md:52, D-35 column 3: "holds each wasm module's resolved graph to a recorded allowlist". The render graph has no package allowlist, only its exact feature set, as the status cell now says. Fix: "holds the decode and video graphs to recorded allowlists".

Counts: D 2, S 5, N 5.
