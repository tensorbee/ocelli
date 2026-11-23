# F-202 selected video base amendment, independent pass 1

Date: 2026-11-15. Author: coordinator Codex. Reviewer: independent Codex agent review_f265. This review assesses the coordinator-authored design reconciliation and D-35, not F-202 implementation or whole-story acceptance.

Disposition: changes required before implementation. Counts: 2 defects, 0 smells, 0 nitpicks. No tolerance, budget or scope decision is requested by these findings.

## Source identity and boundaries

Canonical worktree: `/Users/atulsharma/Documents/projects/tensorbee/ocelli`. Read the complete F-202 plan, its staged amendment against `bcb40b67`, the F-202 scratch handover, the exact amendment review brief, repository instructions and workflow. Product base facts below come from `git show 091c85ad86d4faa1a208f84feda3651bb804b278:<path>`, not the actively changing F-241 worker worktree.

SHA-256 at final review:

| Source | SHA-256 |
| --- | --- |
| `.claude/plans/F-202-design.md` | `b391aedaf6851bf764cb1b7a1aba4910b696298eecb33ba70af92641120326a6` |
| `docs/hld/DEVIATIONS.md` | `09535a7882122c80cbe19fb21d6a7279413f719105153ce9477faa1a55b837d8` |
| Pinned `crates/ocelli-wasm/Cargo.toml` | `fb94c70973444fcfd36ade11f306f6547195f96bd99e872630f175e08a2ed001` |
| Pinned `crates/ocelli-codec/Cargo.toml` | `009670fd0b70c2eb96946f12a5716422bdc1aa602637e4ab84fc9749a2ea1d8a` |
| Pinned `scripts/decode_graph_check.py` | `252abfc150b21ee2d973e3794b55392902f695b2c06f3b36c7d65cbcda940862` |
| Pinned `examples/viewer-react/src/csp-policy.test.ts` | `4a07c0e9aa39e482cbfe333689acbcbbc640e0ea084b04aa991702e17a705b7b` |
| Pinned `scripts/pin_and_size_check.py` | `536eafeaa946ca17be6aaf3ad49158b705a3c16cb6996fd50560b482754bb791` |

The adjacent staged D-32 lifetime correction is explicitly outside this approval. This report does not approve that record, its implementation, or synchronous-throw cleanup. No product files, plan text or index entries were changed. No browser, GPU, benchmark, cargo build, gate or test suite was run. No patient data, F-273 plan or prohibited source was accessed.

## Defect 1: unchanged actual classifier rejects the newly approved decode codec

Location: Scope item 8, plan lines 1499 to 1503. The plan describes the fast path as `wgpu|naga|ocelli-render` and requires `classify_graph` to stay exactly as it is.

Actual pinned guard: `DECODE_PACKAGE` at lines 37 to 38 is `(?:^|\s)(wgpu|naga|ocelli-render|ocelli-codec) v`. It includes `ocelli-codec`. Adding the approved decode allowlist does not bypass that classifier refusal. A correct decode graph containing its required codec remains red if this instruction is followed.

Independent in-memory check: extracted the pinned regex assignment and `classify_graph` function with Python AST and called the actual function, supplying successful exit codes and a render graph containing wgpu. Results were:

- Decode `ocelli-codec v0.1.0`: `decode-worker still links ocelli-codec`.
- Decode `wgpu v30.0.1`: `decode-worker still links wgpu`.
- Decode `ocelli-dicom v0.1.0`: no classifier refusal.

This is a focused predicate probe on representative strings, not a resolved graph or full guard run. The command itself exited 0.

Required repair: explicitly adapt the decode fast path to remove only the now-approved codec ban. Preserve the wgpu, naga and render-package bans, resolved decode allowlist, exact render declaration and separate video restrictions. Include a positive codec-bearing decode case and retained GPU refusal control in the planned guard tests. Do not merely replace the incorrect constant name or line numbers while retaining the instruction to leave the actual predicate unchanged.

## Defect 2: the active plan still gives contradictory render-edge and feature-wiring instructions

The appended factual reconciliation says the obsolete assumptions were corrected throughout, but multiple active implementation and acceptance instructions retain the opposite policy. The review brief expressly requires reconciliation of the active plan, not only an appended override.

Concrete remaining locations:

- Lines 833 to 847, “The guard that anticipates this story”, says F-241 adds codec to the render module and rules that F-202 neither keeps nor reinstates a render-module codec refusal. The pinned selected base does not add that render edge. Its render-worker feature remains exactly the original three entries.
- Scope item 1, lines 1071 to 1080, still describes two new optional dependency declarations and pixel becoming optional. On the pinned base codec and pixel are already optional normal dependencies. Only dicom needs a new declaration. This primary wiring section omits the explicit `ocelli-codec/image` forwarding that Scope item 8 now correctly requires. Distinguish newly enabled decode feature edges from already-existing dependency declarations and state the full selected feature list consistently.
- Scope item 8's closing paragraph, lines 1524 to 1527, still specifies the render list as pre-F-241 names plus the delta F-241's edge resolves, and calls the historical decode list re-verified on `8949c801` without the selected-base qualification in the later dependency section.
- AC10 at line 1754 still requires removal or reconciliation of the old codec-refusal walk on the premise that F-241's render codec edge turns it red. The pinned CSP test at lines 262 to 295 is already a narrow video exception: it compares codec feature lines from all-features against standalone video. F-202 must reconcile that comparison with intentional decode image forwarding while retaining a codec-free standalone render graph and narrow standalone video graph.
- Tests near line 2360 still describe a removed React codec refusal. LLD impact near line 2433 still specifies a 95-name decode list and render list with F-241's recorded delta as delivered documentation content.
- The round-five lead amendment D6 at lines 2666 to 2671 still assigns F-241 a render-worker pin edit and withdrawal of the statement that AC21 needs no amendment. This remains a conflicting authoritative amendment immediately before the new reconciliation.

Required repair: rewrite these active instructions around the actual separate-module base. Explicitly mark genuinely historical observations and prior rulings as superseded where retained. Keep historical 76, 95 and 25 package observations distinct from the actual final standalone allowlists. Align Scope, AC10, AC27, Tests, LLD impact, landing amendments and D-35 on a single guard ownership policy. The correct repair preserves exact render and video guards and changes only the checks that deliberately admit the approved decode route. It does not globally enable codec image features or treat the combined native feature union as a standalone wasm graph.

## Verified policy and adjacent reasoning

The revised Scope item 8, Dependencies, overlap/order section, landing-order paragraph, appended reconciliation and canonical D-35 correctly select the separate video module and explicit decode image forwarding. D-35's revised reason no longer assumes a render-module codec edge. The selected policy itself is coherent, subject to the two implementation-instruction defects above.

Pinned manifest facts establish why the image forwarding is necessary. The shared optional codec dependency has `default-features = false` and `features = ["video"]`. The codec manifest separates optional image decoders behind its `image` feature. Enabling only `dep:ocelli-codec` therefore enables video but does not select those image decoders. Forwarding `ocelli-codec/image` specifically from decode-worker enables the intended image registry. Adding image to the shared declaration instead would widen standalone video too, contrary to the selected policy. This conclusion follows from the inspected feature declarations, not a newly measured package graph.

The pinned guard separately enforces the exact render trio, exact video feature entries and `VIDEO_ALLOWED = {"ocelli-codec", "ocelli-pixel"}` beyond the render package graph. Its generic feature loop currently rejects codec activation and strong or weak codec feature forwarding outside video-worker. The amended plan correctly requires a narrowly named decode exception while retaining rejection of unrelated features. The pinned CSP all-features-versus-video comparison also needs its intentional decode exception. An all-features native run cannot prove standalone module isolation because that union intentionally enables image decoding.

AC27 and the new dependency/order text correctly require actual final graph computation and preservation of video probes. They do not justify inventing final package counts from the historical 95-name list or full-default 25-package delta. F-241's remaining Part 10 landing can change its final manifest, so the implementer must inspect the actual final landed base, justify additions and measure standalone outputs there. This review does not pre-authorize future dependencies.

No change to the selected lazy decode budget, existing render/video budgets, release measurement rule, pixel tolerances or remote route is required to resolve these findings. Existing operator choices stand. The open work is factual design repair and independent confirmation before F-202 implementation, followed by implementation-time guard, graph, size and browser evidence. No feature acceptance is implied by this amendment review.
