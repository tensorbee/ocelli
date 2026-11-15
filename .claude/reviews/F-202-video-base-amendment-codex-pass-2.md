# F-202 selected video base amendment, independent pass 2

Date: 2026-11-15. Author: coordinator Codex. Reviewer: independent Codex agent review_f265.

Disposition: the reviewed factual design amendment is approvable with one nonblocking documentation nit. Counts: 0 defects, 0 smells, 1 nitpick. Both pass 1 defects are resolved. This disposition does not approve unbuilt F-202 code, future F-241 dependencies, final measured graphs or whole-story acceptance. D-32 is excluded.

## Source identity and review boundary

Reviewed canonical `.claude/plans/F-202-design.md` SHA-256 `73abbaaaf653447676a5ae927aad4cda11b48b8b3d3228e55a7d69bbe6c04472` and `docs/hld/DEVIATIONS.md` SHA-256 `09535a7882122c80cbe19fb21d6a7279413f719105153ce9477faa1a55b837d8`. These identities were unchanged at final report preparation.

The product fact baseline remains commit `091c85ad86d4faa1a208f84feda3651bb804b278`. Read it through `git show`, avoiding concurrent F-241 worker changes. Its source hashes are:

| Pinned source | SHA-256 |
| --- | --- |
| `crates/ocelli-wasm/Cargo.toml` | `fb94c70973444fcfd36ade11f306f6547195f96bd99e872630f175e08a2ed001` |
| `crates/ocelli-codec/Cargo.toml` | `009670fd0b70c2eb96946f12a5716422bdc1aa602637e4ab84fc9749a2ea1d8a` |
| `scripts/decode_graph_check.py` | `252abfc150b21ee2d973e3794b55392902f695b2c06f3b36c7d65cbcda940862` |
| `examples/viewer-react/src/csp-policy.test.ts` | `4a07c0e9aa39e482cbfe333689acbcbbc640e0ea084b04aa991702e17a705b7b` |
| `scripts/pin_and_size_check.py` | `536eafeaa946ca17be6aaf3ad49158b705a3c16cb6996fd50560b482754bb791` |
| `Cargo.lock` | `05cc6f5c64393cadfeb60a220dfab1ca0511b3f3a8b50ef0c12373194e9acd0c` |

Read the pass 1 findings, current staged amendment against `bcb40b67`, and current complete plan context. The rescan includes early rulings and historical observations, active scope, consumer/provider map, write set, acceptance criteria, verification, dependency lists, deviations, LLD impact, open questions and authoritative landing amendments. This pass reviewed changes and adjacent contracts against the prior complete-plan reading. It did not re-audit unrelated remote pixel mathematics or browser lifecycle design.

## Pass 1 defect 1 resolved

Scope item 8 now names the actual selected-base `DECODE_PACKAGE` predicate and explicitly removes only `ocelli-codec`. Wgpu, naga and ocelli-render stay banned alongside the resolved decode allowlist. It requires a positive codec-bearing approved decode case and each retained GPU-package negative control. The existing `still-links` wgpu input stays intact. Tests, guard background and the reconciled D6 repeat the same policy.

This directly repairs the pinned function behavior reproduced in pass 1. The actual product guard has not yet been changed, so the current product's codec refusal remains expected until implementation. The report does not claim the planned new positive control already passes the product guard.

## Pass 1 defect 2 resolved materially

The active guard background now accurately describes the pinned React guard: all-features codec lines currently equal standalone video codec lines. The selected repair compares all-features against the intentional combined video-worker and decode-worker codec lines, with standalone render, video and decode isolation checked separately. A union comparison alone would miss an unrelated feature activating an already-enabled codec. The plan therefore explicitly preserves exact declaration checks and generic refusals of unrelated codec activation or forwarding. It also preserves video isolation probes, the narrow video graph and render's exact original trio.

Scope item 1 now accurately distinguishes the existing optional codec and pixel declarations from the new optional dicom declaration. Its exact decode feature list includes the three `dep:` entries and `ocelli-codec/image`. Shared codec defaults stay disabled and shared features remain video-only. Scope item 8, AC10, provider map, write-map React row, Tests, D-35 narrative, LLD impact and reconciled D6 agree on the active guard ownership policy.

The Scope item 8 footer now calls the listed package sets historical observations. Dependencies explicitly requires final standalone render, video and decode graph computation on the actual landed F-241 base and rejects using the historical full-default-codec delta as render's final allowlist. The final selected-base section repeats this obligation. Earlier R1 and round-three rulings remain historical text, but revised D6 explicitly supersedes their render-edge and render-pin-edit ruling, and the active implementation sections follow the corrected policy.

## Nitpick 1: stale lockfile summary and shortened write-set description

Compatibility near lines 1678 to 1680 still says `Cargo.lock` gains two new decode-feature edges and the pixel option edge. The pinned lockfile's ocelli-wasm dependency array already includes codec and pixel, matching their existing optional declarations. Only dicom is absent from that array. The exact future lockfile diff still depends on implementation on the actual landed base.

Write-set item 6 near line 1960 still summarizes the manifest edit as the decode feature's three edges without mentioning its fourth feature-list entry, image forwarding. This is incomplete shorthand rather than an ambiguous active feature contract because corrected Scope items 1 and 8 state all four entries exactly.

Suggested correction: describe the lockfile as regenerated for the actual manifest change, and write-set item 6 as three optional dependency activations plus explicit codec image forwarding. This nit does not block the factual amendment or require an operator decision.

## Adjacent constraints and outstanding evidence

Enabling the existing video-only codec dependency without forwarding image would not enable the selected image registry. Globally enabling image on the shared declaration would widen standalone video. The corrected feature selection avoids both cases. Combined native feature unification remains distinct from standalone wasm graph evidence. Canonical D-35 matches the selected optional dependency trio, explicit image forwarding and separate video custody. The adjacent D-32 amendment receives no approval from this report.

No module, budget, tolerance or page policy relaxation is introduced by the reviewed repair. No new operator decision is needed to resolve these findings. F-241's remaining Part 10 additions are still subject to their own review and final landed-base measurement. Historical 76, 95 and 25 package observations remain historical, not final predicted allowlists.

Implementation must still land the exact manifest and guard changes, demonstrate positive codec-bearing decode acceptance and retained GPU refusals, retain declaration and unrelated-feature probes, regenerate actual standalone graphs and census, measure release outputs and complete the approved feature tests. None of that implementation or acceptance evidence is claimed here.

This pass performed read-only source inspection and lockfile parsing. Those commands exited 0. No cargo build, guard suite, gate, browser, GPU or timing measurement was run. Pass 1's in-memory predicate probe is prior bounded evidence, not a new pass 2 test run. Only this report was written. No product, plan or index edits, staging, commit or delegation occurred. No patient data, prohibited sources or F-273 plan was accessed.
