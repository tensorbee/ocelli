# F-241 C3 shipping native query and Session adapter review

Frozen full tree `baa93e3ec1b6cd678d7af79c710e99b9d20468c7` over accepted CPU tree `1f00779e4dd0635789248a04e00f95f153025d54`, worktree `/private/tmp/ocelli-s48-f241-query-glm`. Intermediate `edd69cf2dd0a097e9ea10425cc9373fb31202e9e` has identical native/Cargo bytes. The only child change is the approved graph checker pin. HEAD091c85ad remains unchanged.

**0 defects, 0 smells, 0 nitpicks** within this bounded native adapter and approved graph delta. Read-only source/receipt/probe inspection only. No tests, builds, browser/GPU, measurements or mutations run by this reviewer. Final root checks and artifact/runtime integration remain separate acceptance work.

## Actual ownership and qualification boundary

The synchronous wasm export in video_glue.rs reaches the actual worker Session through existing with_session try-borrow. A failed Session borrow produces global14 without touching a ticket. Inside the Session borrow, VIDEO.try_borrow distinguishes Busy from Absent rather than turning contention into released17. Actual VIDEO supplies only its accepted opaque epoch. Neither wrapper nor shared body reads or writes OPEN_INTENT, claims an open, touches the global refusal/WAITS, calls a decoder or changes source/window/range state.

video_query_readback handles Busy before taking any bulk. Its following ticket/commitment helper performs substantial distinct ownership and qualification work, so this split is not a forwarding-only alias. Foreign/missing/reused tickets return global13 while leaving another owner untouched. An owned length mismatch consumes that slot and returns13. The actual input Vec is passed into the existing engine without cloning or reparsing.

The adapter qualifies selected index against `Session::has_committed_video_frame(selected, active_epoch)` before lending committed-frame identity. It reads actual last_meta geometry and borrows flat Stored samples from Session. A remembered displayed index or caller-matching source epoch cannot substitute for actual Session commitment under that epoch. No new revision counter/getter or pixel copy is introduced. Target revision remains opaque correlation only.

Adversarial combinations remain correctly separated: a malformed owned packet is a global22 parse refusal. Valid records with Absent source refuse17 before numeric work. Record/source epoch disagreement refuses16. Matching source but absent or foreign-epoch Session commitment refuses21. A scroll invalidates native commitment even if a previous bitmap remains visible. Returning to old pixels is not sufficient. Recommit restores eligibility. Numeric22/work23/allocation24 keep their established boundaries. Actual Session and source epochs are compared for equality, never ordered or conflated with generation.

## Engine, codes and allocation preservation

The accepted engine is promoted into the video-worker route rather than copied into a new implementation. Its kernel/resource code and repaired output framing52/144/32 are retained. Six engine code constants now refer to the typed VideoRefusal catalogue, which adds21-24 without changing1-20. The new global pre-parse refusal helper reserves12 bytes fallibly and returns empty on failure, with no attempted allocating error fallback. Normal evaluation still funds224 bytes first and retains the previously reviewed920032 native plus128544 external payload admission policy.

The injected allocation seam remains private to the module chain, all production callers passNone and no export exposes it. No accepted CPU arithmetic, membership-mask logic, edge-drop timing or result-header contract changes in this promotion.

## Controls and evidence qualification

Nine new adapter tests use actual Session::open_video(1), assert video policy, configure a real stack, compute relative Scroll commands and commit the raw3x2 fixture. Ticket retention/reuse/owned bad length and absent/stale/busy outcomes use the same shared body reached by the export. Window kind7 and invert kind9 are actual valid commands with their effects asserted before querying. Raw values above255 and below0 remain exact. A paired identical Session without a query supplies the pending-ring control because copy_ring itself drains events. Cache pressure, committed metadata/frame/sample bytes and pending history are compared, avoiding a drain-versus-drain false positive.

The test named a_second_row_rectangle_selects_only_the_bottom_row actually exercises the documented cross-row last-column rectangle, selecting(2,0) and(2,1). Its literal means45/90/13.5 and deviations15/30/4.5 correctly distinguish both rows. No bottom-row-only numeric evidence is inferred from its name.

The Cell-based intent test proves the native seam does not mutate the supplied cell. It is not an actual pending WebCodecs support continuation. Actual wasm VIDEO/Session borrow contention and pending-candidate/browser proof remain later controls, not established by constructing the Busy enum in native tests.

Root's independent copied-source receipt `results-edd69cf2.json` records exit0 for two actual-Session combination probes, including selected ROI NaN versus finite point and a source/request epoch that agrees with itself but not the Session's new committed epoch. The private guard-bypass receipt records intended101 followed by exact restore and two passing tests. This is meaningful qualification sensitivity, not a product edit or actual wasm/browser claim. Native bytes are unchanged through baa93, so that source-specific evidence bridges. Author204/default61 tests and wasm32 checks are separately reported receipts. Root's final13 checks were starting at assignment.

## Graph and remaining acceptance

The dev-only geom stopgap becomes an optional dependency activated by the named video-worker feature. Cargo.lock is unchanged. The checker adds only exact `dep:ocelli-geom` feature membership and the named local geom package allowance, preserving other restrictions. Root's unique-package audit shows render77 and decode30 unchanged, video112 to113 with only local ocelli-geom0.1.0 added and no external version changes. The receipt explicitly corrects earlier repeated-entry counts and records applied graph approval. These are inspected graph receipts, not reviewer-run cargo graphs.

Only the six declared paths differ. No Session implementation, canvas, TS/worker, browser or matched artifacts change in this component. Shipping source promotion and wasm32 compile receipts do not establish a rebuilt/reviewed matched module, release size, browser query consumers or actual exported-runtime behavior. Those remain open, as do source replacement/pending support compositions under real WebCodecs. Whole F-241 remains open.

Immutable SHA256 values:

- `crates/ocelli-wasm/Cargo.toml`: `8b281a05c88d9e338a56ace2f6cbc0e95d14e27ea1ca373d70aefcd925f17534`.
- `crates/ocelli-wasm/src/video.rs`: `49a76eaafaa8d5f35b55d697446a7bbc12cf6b715adb60c45d56ddd4b651968a`.
- `crates/ocelli-wasm/src/video/query.rs`: `e85b4eb6b4751ec6523fd0a881155eee568dbde0fc45afb328fd567b6b239a6c`.
- `crates/ocelli-wasm/src/video/query_engine.rs`: `c3ebb1b0b6f1a1aefb36e05cc939462cf48856777c3da457076bb9de1a08e14f`.
- `crates/ocelli-wasm/src/video/video_glue.rs`: `042240164dbccc9027432f798a5424310cbfbb4f653dbf35b641fc16747c0ef1`.
- `scripts/decode_graph_check.py`: `51e0815bcc8c7676b34af7dd3ca01509ab11ffbaf06a4674c2e1aec2ba3ec11b`.

## Coordinator acceptance

Accepted bounded C3 source component at
`baa93e3ec1b6cd678d7af79c710e99b9d20468c7`. Independent review0D0S0N and
root13 checks pass with stable source/index, native204/default61 and explicit
wasm32 video/render/decode compilation. Valid isolated receipt:
`/private/tmp/S48-F241-root-query-native-adapter-isolated-baa93e3e/results.json`.
The first shared-target replay included2 private probe tests and is explicitly
invalid for acceptance. It is retained as such, not credited. Acceptance and
probe reruns use distinct fresh Cargo target directories.

The2 independent actual-Session consumer probes and their intended guard
mutation/exact restoration pass under the separate probe target. They bridge
from edd69cf2 because only the checker changes between those trees. Records:
`/private/tmp/S48-F241-root-native-adapter-probe/results-edd69cf2.json` and
`/private/tmp/S48-F241-root-native-adapter-probe/mutation-results-edd69cf2.json`.

This approves shipping source and the native ownership seam. It does not
approve new built artifacts, actual wasm query execution, public TS query
consumers, pending WebCodecs support interactions, memory acceptance, the
folder viewer or F-241 completion. No canonical product integration follows.
