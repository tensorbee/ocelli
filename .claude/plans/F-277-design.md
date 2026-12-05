# F-277, Per-image auto window memory bounded

**Status**: approved
**Epic ref**: E38.67
**Sprint**: S48
**Estimate**: 1w

## Lead amendment after design round 1

The independent review of round 1 found 2 defects, 6 smells and 11 nitpicks,
confirmed 24 facts and every derived number, and confirmed that the strided
route is bit-identical to `auto_window` in all reachable cases. The rulings,
all applied in this revision. The instrument ruling in D1 here was
superseded by round 2's prewarm and then by round 3's decode-only
high-water-mark route, both recorded below.

- **D1, the instrument.** A counting `GlobalAlloc` needs `unsafe`, which the
  workspace forbids outside two named files and which
  `scripts/unsafe_allowlist_check.py` refuses. **No new dependency and no
  allocator.** The measurement is the release binary's peak RSS through the
  existing `tools/bench` `measureResident` harness pattern, at 8192 x 8192,
  before and after, scoped to a 16-bit input, with a phase argument that makes
  the difference the transient. AC1 and AC2 are rewritten on that instrument.
  The boundary section's `unsafe: none` stays true only with it. Refined by
  the round 2 ruling below, which replaced the first phase argument with a
  prewarm.
- **D2, AC3's two routes.** The frame route and the whole-slice route share
  the refactored core, so a core mutation moves both. AC3's rejected column is
  limited to route-specific errors. Core mutations are assigned to the
  unedited F-227 fixtures in `crates/ocelli-pixel/tests/auto_window.rs`,
  pinned by AC7's passes without edit. One hand-computed expected window for a
  frame over 2^20 samples is added. f32 fields are compared with `to_bits`.
- **S1.** The source length is checked before the padding branch.
  `FrameRead` returns `Decode` for both halves. AC6 tests the
  unreadable-padding plus short-source combination.
- **S2.** AC5 covers 8, 16 and 32-bit containers.
- **S3.** The rejection argument rests on the N_max figures, not on a
  comparison against the entire kept resident bound.
- **S4.** The open question gains the option of lending the permit's counted
  `Workspace.scratch` to the per-image pool during `decode_held`, with its
  cost, weighed against (a) and (b), with a recommendation and the budget
  answer.
- **S6.** `more.html`'s Library API details lists every public auto window
  entry point. `auto_window_frame` and `FrameRead` join the user-facing
  documentation impact.
- **Nitpicks taken.** N1 `charged_bytes` is at `preview.rs` 724. N2 `WORKERS`
  is cited at `schedule.rs` 23 with its const at 24. N3 the policy paragraph
  is at `more.html` 480 and the tiers paragraph at 481, each named. N4
  `HOME_WAIT` is how long a decode waits for its home worker before any
  worker takes the job, not a wait before answering busy. N5 the RED run is
  the Approach's first step. N6 the reader is `pub(crate)` throughout. N7 the
  mid-read `stored_sample` error flows to the truncate, stated. N8 the f32
  comparison is `to_bits`. N9 AC2's slack is measured, not assumed. N10 the
  `grey_file_windowed` write in `serve.rs` is named as this story's own test
  addition and is not shared with F-275, which declares no server change at
  all (corrected by the round 2 ruling D3). N11 the tier A and B rows read
  full, unchanged bits.

## Lead amendment after design round 2

The independent review of round 2 found 6 defects, 5 smells and 8 nitpicks.
The prewarm instrument this ruling required is superseded by round 3's D1,
recorded below, which replaced it with a decode-only route and a kernel
high-water mark.

It confirmed AC3b's window, the stride bound, the AC5 values, the budget
figures, option (c)'s rejection, the `decode_held` count, every line cite in
`auto_window.rs`, `stored_pixel.rs`, `preview.rs`, `held.rs`, `schedule.rs`
and `serve.rs`, the tier rows and the prose. The rulings, all applied in this
revision. Every changed fact was re-executed against the tree in this round.

- **D1, the instrument is a prewarm.** The release binary runs
  `Viewer::server` (`held.rs` 1029 to 1032, read this session), so a
  body-form preview goes through `pooled_body_preview` (`serve.rs` 936 to
  963, 1084 to 1125), not the direct `preview_frame` path, and the posts'
  buffer reuse defeats the round 1 phase argument, so both AC1's floor and
  AC2's discrimination fail without a prewarm. The ruling is a prewarm, and
  the derivation below, executed against the tree this session, shows the
  four-post prewarm pins the difference to the transient exactly. Two
  premises of the ruling were corrected in place, stated plainly: the
  render phase's growth for this 16-bit input is grey, not scratch, because
  the frame renders through the table path, and that grey cannot be
  prewarmed at all, because a grey over the 17,400,000 byte cap is never
  kept (`return_reply`, `held.rs` 809). What the prewarm equalises is the
  two posts' body and samples allocations, and what it must never create is
  a freed block the vector's size or larger. The prewarm count is four
  posts, one per body slot, not two.
- **D2, the cornerstone floor.** cornerstone 5.8.2's fallback window is
  computed from a minimum and maximum that `getMinMax` produces by scanning
  every decoded pixel (`decodeImageFrameWorker.js` 42, assigned at 89 to 90,
  and `createImage.js` 222 to 224 in the non-worker path). The floor claim is
  rewritten: the scan allocates nothing beyond the decoded array itself, so
  the conclusion no full-frame allocation for the window stands. The source
  was read this session in the main checkout at
  `/Users/atulsharma/Documents/projects/tensorbee/ocelli/tools/oracle/node_modules/@cornerstonejs`
  and the quotes are verified (N4).
- **D3, write ownership from the sibling plans.** The round 2 text shared
  `serve.rs` with F-275. F-275's plan line 171 declares no change to
  `serve.rs`, `series_window.rs`, `preview.rs` or `held.rs`, so that claim is
  withdrawn and the ownership section is rewritten from the six sibling
  plans. F-248 writes `serve.rs` for its dispatch arm and route tests.
  F-275's plan line 299 expects F-277 to write `tests/preview.rs`, which
  F-277 does not, and that conflict is flagged for the coordinator below.
- **D4, the harness's own records.** `docs/lld/benchmarks.md` and
  `tools/bench/tests/viewer_work_test.mjs` join the write set and AC8, with
  what changes under each budget answer.
- **D5.** AC3b's rejected column loses the pool wording, which AC2 owns.
- **D6.** AC3's rejected column lists only route-specific errors. Masking and
  sign extension stay in AC5. AC3's frames cover big-endian and 8 and 32-bit
  containers.
- **S1.** `file_window_of` keeps its own `sample_count` check returning
  `Attribute` ahead of the route. The library variant for that case is named.
- **S2.** `file_window_of` is tested directly in `preview.rs`'s test module
  with a short slice and an `Err` padding, and that module is named in the
  write set.
- **S3.** Option (d)'s cost is corrected: every grey preview already grows
  the permit scratch to the full frame through `grey_from_samples`' resize,
  so (d) adds growth only on the decode-only routes.
- **S4.** Option (b)'s additional touched records are listed, and option (a)
  is stated to leave them unchanged.
- **S5.** The new subject row is written verbatim below, after D1 settled the
  workload.
- **Nitpicks taken.** N1 `add_frame`'s leave-unchanged sentence is at
  `auto_window.rs` 247 to 248. N2 the `createImage.js` fallback quote is at
  325 to 330. N3 `toWindowLevel` is `windowLevel.js` 3 to 7. N4 the
  cornerstone quotes are verified, per D2. N5 the kept-taken-as-the-stride
  mutant is deleted from AC3, per D6. N6 the kept-total sentence is
  `cache.md` 203 to 204. N7 `ensureViewerBinary` is at `viewer_work.mjs` 306
  to 315, and 302 to 304 is `ensureReleaseBinary`, which wraps it. N8 the
  line 35 quote of the HLD's decode rule substitutes a hyphen for the em dash
  the HLD carries, because this plan is prose-checked and `docs/hld/` is not.

## Lead amendment after design round 3

The independent review of round 3 found 4 defects, 2 smells and 3 nitpicks.
It confirmed every line cite it sampled, all arithmetic, the body slot
rotation, the trailing padding fast path, the decode_held count, the open
question costs, the sibling cites, the tiers and the prose. It found the
instrument itself unsound, so the lead ruled the fallback below. Every
changed fact was re-executed against the tree in this round, and the two
mechanics the new instrument needs were verified on this session's host and
are stated with their verification.

- **D1, the body is not freed before the render, so the instrument moves to
  a decode-only route with one fresh process per case.** Round 2's
  derivation assumed `drop(body)` freed the body before `render_capped`. It
  does not. `drop(body)` at `serve.rs` 1106 runs `BodyHome::drop` (1062 to
  1070), which calls `retire_bytes` (schedule.rs 549 to 554), and
  `retire_bytes` only sends the bytes to the home worker (the send at 553).
  They are freed by `drain_retired`, which the worker loop runs after
  `job()` returns (schedule.rs 500 to 505, the drain at 504 after the call
  at 501), while `render_capped` (serve.rs 1109, in the `Ok` arm that opens
  at 1108) runs inside that job. So the control's render phase holds the
  body, the samples and a fresh grey above its decode phase, and the
  corrected base difference is about vector + pool - grey =
  272,629,760 - 67,108,864 = 205,520,896, below AC1's 268,435,456 floor,
  which was therefore unattainable on the render route. LEAD RULING: take
  the decode-only route. One fresh viewer process per case, the windowed
  control against the no-window case, equal-length files. The measured path
  is POST /file then POST /value, whose `decode_for_value` (serve.rs 2034)
  runs `decode_held` (2057) and so `file_window_of` (preview.rs 1203,
  inside `finish_decode`), with no grey render: its own doc says the decode
  is "the one `/preview` runs on a frame miss, with the same inflight
  charge and sample buffer, and no grey" (serve.rs 2028 to 2033). Verified
  by reading that chain this session. The measurement is the server
  process's kernel high-water mark, the maximum resident set size from
  `/usr/bin/time -l` of the child at exit, not a 20 ms ps sampler, so no
  sampler gap argument is needed. The prediction is restated for a fresh
  process below: the vector plus the pool, 272,629,760, AC1's floor restated
  on it as the vector alone, 268,435,456, and AC2's discrimination restated
  on it. The bench harness change this needs in `tools/bench` is the
  rewritten subject row and the new runner, stated under the round 2 S5
  ruling and the scope.
- **D2, delete every allocator-invariance claim, the four-not-two
  rationale and the 138,412,032 and 4,194,304 chain figures.** The pinned
  allocator is stated instead. The workspace pins `mimalloc = "=0.1.52"`
  (workspace `Cargo.toml` line 169), which builds `libmimalloc-sys` 0.1.49
  (`Cargo.lock` lines 970 to 972), whose `build.rs` selects the v3 sources
  unless the `v2` feature is set (build.rs lines 8 to 12), and v3 is
  mimalloc 3.3.2 (`v3/include/mimalloc.h` line 11, `MI_MALLOC_VERSION
  30302`). Where the fresh-process derivation relies on allocator
  behaviour it cites: huge allocations served from arenas shared between
  threads (`v3/src/arena.c` lines 12 to 13, the fresh-area path 746 to
  778, the singleton path 978 to 988), the very large search a first fit
  from the start over whole empty chunks (`v3/src/bitmap.c` 1902 to 1940,
  `mi_bbitmap_try_find_and_clearN_`), one chunk 512 slices of 64 KiB, that
  is 32 MiB (`v3/src/bitmap.h` lines 19 to 24), and the purge delay 1000
  ms (`v3/src/options.c` line 140, scheduled at `v3/src/arena.c` 2059 to
  2075). All paths are relative to the cargo registry,
  `registry/src/index.crates.io-1949cf8c6b5b557f/libmimalloc-sys-0.1.49/`.
  A fresh process needs no retention argument at all: nothing of the
  vector's size has been freed before the decode, so there is no freed
  block to reuse. The allocator facts are recorded where the derivation
  names them so the dependence is stated rather than assumed.
- **D3, AC2's rejected column states the smallest residual it detects and
  names its mutant.** Superseded by round 4 D1's fixed run count and the
  round 5 N1 ruling, which set the resolution condition at
  `2 * s + 2 * sigma < 67,108,864` and the smallest detected residual at
  `2 * s + 2 * sigma`, replacing this record's slack-plus-spread form.
  The named mutant stands: a one-byte-per-pixel copy, 67,108,864 bytes
  at 8192 squared, which with the pool predicts 71,303,168, stated with
  numbers in AC2.
- **D4, mechanical validity criteria fixed in advance, replacing
  "materially under the prediction invalidates the run".** Every post
  answers 200. The no-window post's proof that the auto branch ran is two
  observables: the /value post answers `X-Ocelli-Source: decoded`
  (serve.rs 1799 and 1806 to 1808, emitted at 2682 to 2686), and POST
  /inspect by id answers empty `windowCenter` and `windowWidth`
  (preview.rs 3586 to 3597), the decode-free proof that the file stores no
  window, which is the auto branch's own condition (preview.rs 1296). The
  round 3 wording named `X-Ocelli-Auto-Window: image` on the no-window
  post. That header rides only replies that carry a grey (serve.rs 2697 to
  2709), and the decode-only route never builds one, so the substitute
  pair above is its mechanical equivalent, stated plainly here. GET
  /held's budget agrees (serve.rs 876 to 877). The binary identity is
  recorded. The process is fresh. A valid base run under the floor is
  recorded and goes back to the coordinator as a derivation failure,
  never repeated and never tuned.
- **S1, figures are growth over the resident set before the measured
  post**, never live sets. The derivation states each case's peak as the
  pre-post resident set plus named growths.
- **S2, the sampler adequacy argument is dropped.** The kernel high-water
  mark is not sampled and has no gap. No sampler is kept, so there is no
  per-post sample count or largest gap to record. The runner records the
  parsed HWM line and the criteria instead.
- **Nitpicks taken.** N1 the sample buffer is stated as the one buffer a
  decode claims: on the measured route through `claim_sample_buffer`
  (held.rs 1713 to 1715, a pop from a free list that is empty in a fresh
  process, so it allocates), on the preview route through
  `claim_parked_buffer` (held.rs 1723 to 1727), parked back by
  `recycle_sample_buffer` (held.rs 1729 to 1736). N2 the
  flagged-for-coordinator paragraph adds that F-279 also only reads
  `tests/preview.rs` (F-279 lines 597, 655, 831 and 870, checked this
  session), so F-275 owns the edit it expects. N3 the per-worker chain
  figures are deleted with the prewarm.

## Lead amendment after design round 4

The independent confirmation of round 4 found 2 defects, 5 smells and 5
nitpicks. It confirmed the route has no grey render (`value_route`,
serve.rs 1774, through `decode_for_value` at 2034, `decode_held` at 2057,
`finish_decode`, `held_from_samples`, `prepare_held` and `file_window_of`'s
call at 1203), that nothing frame-sized differs between the two cases
except the auto branch, that `OCELLI_CACHE_MIB=512` is required, all
arithmetic, the cites, the open question, the tiers and the prose. It also
measured on this host that `/usr/bin/time -l` still prints rusage after
SIGTERM to the `pgrep -P` child, with the `time: command terminated
abnormally` line, that a freed written 268,435,456-byte buffer still counts
in the child's maximum resident set size, that the unit is bytes, and that
runs agree to about 147 KB. Every changed fact below was re-executed
against the tree and this session's host.

- **D1, AC2's slack must not come from the run it judges.** A slack
  measured on the same runs that are judged cannot judge them, so the run
  count is fixed in advance: three paired runs, one pair being the
  windowed control and the no-window case in two fresh processes, on the
  base tree and three on the changed tree, all six differences recorded.
  `s` is the largest of `|D_base,i - 272,629,760|` over the three base
  runs. `sigma` is the larger, over the two trees, of max minus min of the
  difference across that tree's three runs. AC1's floor,
  268,435,456, applies to every base run. AC2 passes when every
  `D_changed,i <= 4,194,304 + s + sigma`. The instrument resolves the
  named one-byte-per-pixel mutant, whose residual is about 71,303,168,
  when `2 * s + 2 * sigma < 67,108,864`, derived from
  `71,303,168 - s - sigma > 4,194,304 + s + sigma`, the mutant's figure
  carrying the same systematic offset `s` (round 5 N1), and the smallest
  residual above the pool the instrument detects is `2 * s + 2 * sigma`.
  Otherwise the numbers go to the coordinator. This ruling is written
  verbatim in AC2, in the subject row's note and in the Approach.
- **D2, the pixel content is pinned.** The two case files carry
  `filledPixels(67,108,864, STORED)` with `STORED = 50`
  (viewer_work.mjs lines 18 and 210), no Pixel Padding Value, slope 1 and
  intercept 0. The derivation sentence: `add_frame` pushes only samples
  that are neither stored zero nor padding (auto_window.rs 274 to 283),
  the pool is `Vec::with_capacity` (auto_window.rs 226) so its pages are
  resident only when pushed, and stride 64 gives 1,048,576 counted
  values, so the pool's 4,194,304 bytes are written.
- **S1, the validity criteria are completed, each mechanical.** The six
  criteria are listed in AC1 and the subject row: the pre-post `GET
  /held` census, the single `pgrep -P` child, the `/file` held flag, the
  SIGTERM ending with time's terminated-abnormally line, the HWM line
  parsed exactly once beside darwin's peak-footprint line, and the
  memory pressure level at 1 before and after each case. The padding
  element is pinned to the shape `inspect_drops_the_pixel_payload`
  proves (preview.rs 4609 to 4644, the element at 4612 to 4617):
  explicit VR little endian, tag FFFC,FFFC, VR OB, 2 reserved zero
  bytes, a 4-byte length, so the 36-byte delta the two window elements
  and the VOI function span (WC 10, WW 12, VOI function 14, recomputed
  from `shortEl`'s 8-byte header plus the padded `textPad` value) is a
  12-byte header plus 24 zero bytes. A base difference at or above
  339,738,624 is invalid and goes back to the coordinator, the bound
  fixed before the run, 272,629,760 plus half the re-parse's
  134,217,728, because a re-parse through the fallback at preview.rs 818
  to 835 would add about 134,217,728 in the no-window case only (round
  6 D1, replacing the self-referential `272,629,760 + s + sigma` bound).
- **S2, the mutant run is part of the Approach.** The named mutant is run
  once on the changed tree: a `Vec<u8>` of `count` bytes, every byte
  written, kept alive across `auto_window_frame`, never an `alloc_zeroed`
  buffer left untouched. AC2 must go red on it. The mutant is reverted
  and the result recorded.
- **S3, the runner's own test file.**
  `tools/bench/tests/viewer_auto_window_peak_test.mjs` tests the runner's
  pure functions over a captured stderr sample carrying both lines and a
  viewer log line, each failing validity criterion, and the threshold and
  mutant arithmetic. It joins `bin/ocelli.sh`'s bench list (lines 257 to
  281) on the `viewer_colour_frame_test.mjs` precedent, which is the list
  entry at line 275. Both files join the write set, with an ownership
  note for `bin/ocelli.sh`.
- **S4, every exit path of the runner signals the viewer pid.** This
  includes the two rejection branches `startViewer` already has, the URL
  timeout at viewer_work.mjs 378 to 383 and the reserved-port refusal at
  389 to 395. Each signals the viewer pid, never `time`'s own pid, and
  confirms the viewer is gone before the runner reports.
- **S5, the chunk sentences are deleted.** The claims that the vector is
  exactly 8 chunks, that the mutant is exactly two 32 MiB chunks and that
  every figure is representable without rounding slack are gone. Blocks
  over 32 MiB are not carved from a chunk: they are singleton pages sized
  `mi_slice_count_of_size(info_size + block_size)`
  (`c_src/mimalloc/v3/src/arena.c` 977 to 988, the slice count at 983,
  and `c_src/mimalloc/v3/src/bitmap.h` 19 to 24), so the vector spans
  4097 slices of 64 KiB. Figures are stated as bytes of written pages.
  The body cancellation is worded as the same requests in the same order
  to the same pinned allocator, with no whatever-the-allocator-does
  claim.
- **Nitpicks taken.** N1 the mimalloc paths are under
  `c_src/mimalloc/v3/`, corrected in the boundary section and in the
  round 3 amendment's record here: its `v3/src/...` cites are
  `c_src/mimalloc/v3/src/...` beneath the registry checkout. N2
  `native_byte_slice` (preview.rs 2004 to 2008) never runs on this
  route: `decode_held` hands over the split-off span (preview.rs 818 to
  832) and `decode_frame` borrows it (preview.rs 1880,
  `note_borrowed_decode` at 1902), re-cited in the route shape and the
  derivation. N3 inspect by id is `inspect_route` (serve.rs 2182) over
  `kept_reply` (2191) or `inspect_json` (2195), not
  `held_or_body_json`, which serves `/headers` (2268) and `/conformance`
  (2303). N4 the `/value` post has no body: the bytes are `/file`'s
  `Held::File`, and the `drop(bytes)` at serve.rs 2069 drops a shared
  handle, an `Arc<PostedBytes>` (held.rs 209 to 212), so the wording is
  fixed in the route shape and the derivation. N5 `file_window_of` at
  1203 is a call inside `prepare_held` (1099) via `held_from_samples`
  (defined at 950, called at 1055, and its own call of `prepare_held` is
  at 958), the function itself defined at 1276,
  and the cites now name both.

## Lead amendment after design round 6

The coordinator applied round 6's confirmation directly (0 defects, 2 smells,
1 nitpick). The two ordering checks of round 5 S1 gain named red cases in the
unit test rows. The slack wording is corrected: `s` is fixed from the base
runs before the run it judges, and `sigma`, the larger spread, includes the
judged tree's spread and is bounded by the step 7 re-check, which leaves the
detection floor `2 * s + 2 * sigma` unchanged. The stray "round 6 D1"
references now read "round 5 D1".

## Lead amendment after design round 5

The independent confirmation of round 5 found 1 defect, 3 smells and 6
nitpicks. It confirmed round 4 D1 applied verbatim apart from the two lead
rulings below, all the arithmetic it names, D2, every other S1 criterion
as mechanical and observable, the split path, S2 to S5, the tiers, the
write set and the prose. Every changed fact below was re-executed against
the tree in this round.

- **D1, the base upper bound is fixed in advance.** Round 4 S1's base
  upper check, a base difference above `272,629,760 + s + sigma`, was
  self-referential: `s` is defined from the same base runs, so
  `D_base,i <= 272,629,760 + s` always holds and the check could never
  fire. LEAD RULING: a base difference at or above
  `272,629,760 + 67,108,864 = 339,738,624` is invalid and goes back to
  the coordinator, the bound fixed before the run, 67,108,864 being half
  the re-parse's 134,217,728, because a re-parse through the fallback at
  preview.rs 818 to 835 would add about 134,217,728 in the no-window
  case only. Applied in AC1, the Approach's step 1, the subject row's
  note and the round 4 S1 record here, and the runner test gains a red
  case for the bound.
- **N1, the mutant resolution condition is `2 * s + 2 * sigma`.** Round
  4 D1's `s + 2 * sigma` dropped the mutant's own systematic offset: the
  mutant's figure carries the same offset `s`, so detection needs
  `71,303,168 - s - sigma > 4,194,304 + s + sigma`, which is
  `2 * s + 2 * sigma < 67,108,864`. The smallest residual above the pool
  the instrument detects is therefore `2 * s + 2 * sigma`. Written in
  the round 4 D1 record, in AC2 and in the subject row's note.
- **S1, the steps are ordered.** The Approach's step 1 records `s` and
  the base spread only, with `2 * s + 2 * (base spread) < 67,108,864`
  as an early check, because `sigma` is the larger of the two spreads
  and the changed tree's runs do not exist yet. Step 7 sets `sigma` to
  the larger of the two spreads, re-checks
  `2 * s + 2 * sigma < 67,108,864` and sends the numbers to the
  coordinator if it fails, all before the AC2 threshold check and the
  mutant run.
- **S2, the round 3 D3 record is marked superseded** by round 4 D1's
  fixed run count and N1 here, as the round 1 and 2 records are marked.
- **S3, benchmarks.md keeps its five-subject sentence.** Lines 693 to
  695 of `docs/lld/benchmarks.md` describe F-216's own five subjects and
  stay as they are, read this session. One sentence after them names
  `viewer.auto_window_peak`. Reworded in AC8, the consumer row, the LLD
  impact and write set item 14.
- **Nitpicks taken.** N2 the padding test cite is preview.rs 4609 to
  4644 with the element at 4612 to 4617, corrected in the derivation
  paragraph. N3 the bench gate's justification reads one new runner, the
  harness module `viewer_work.mjs` and two test files. N4 the
  padding-shape criterion joins the subject row's validity sentence.
  N5 the runner test adds hand-computed cases for a base run below the
  prediction taken in absolute value, the changed tree carrying the
  larger spread, one base run under 268,435,456 failing the floor while
  others pass, and the criteria checks take a recorded case object,
  statuses, headers, pgrep output and sysctl readings, as well as the
  stderr sample. N6 on a `pgrep -P` count other than one, the runner
  signals every `pgrep -P` child of the `time` pid and confirms none
  remains before reporting, written in the scope runner bullet, AC1 and
  the subject row.

## Operator decision, 2026-11-14

The operator chose option(a): keep total528,194,192 bytes, widen the pool term and reduce fixed allowance24MiB to16MiB, conditional on proving the smaller allowance covers the binary, stacks and measured allocator slack. No budget increase is authorized. If that proof fails, preserve the failed evidence and leave approval/completion unmet rather than silently raising the total.

## Normative source, transcribed

**HLD section 20, Cache and allocation discipline**
(`docs/hld/17-cache-and-allocation.md`, the two rules read this session at
lines 33 and 35):

> - **No allocation in the render loop.** Pre-size everything at viewport
>   creation. A frame that allocates is a frame that can stutter.
> - **Decode into caller-provided buffers** - fn decode(&self, src: &\[u8\],
>   out: &mut \[u8\]), never a Vec returned per frame.

The HLD line carries an em dash where this quote shows a hyphen (N8). The
substitution is noted here rather than made silently, because this plan is
prose-checked and `docs/hld/` is exempt.

**HLD section 26, Performance rules** (`docs/hld/23-performance-rules.md`,
read this session, the first and last bullets of section 26):

> - No allocation in the render loop.
> - Measure with the benchmark harness before optimising anything. The
>   intuitions that work in JavaScript do not transfer.

**HLD 27.2 R3** (`docs/hld/24-agent-code-standards.md` line 48): every
function doing pixel arithmetic needs a fixture test with hand-computed
values, citing the DICOM section.

**The resident bound as it stands** (`docs/lld/cache.md`, lines 196 to 207,
the current statement after F-227, read this session):

> F-227's series window pools are a named term of the same bound, `P * 4 MiB`.
> Each `/series-window` round reserves one `AutoWindowPool` of at most 2^20
> `f32` values, 4 MiB, when it starts and holds it until it ends, outside
> `OCELLI_CACHE_MIB` and not reported by `GET /held`. At most `P` rounds run at
> once through `Viewer::acquire_round`, and a round beyond them waits for one to
> end. Four rounds asked for at once held 8,388,608 bytes of pool, measured.
> The resident bound is therefore `B + 4 S_max + P (2 S_max + 5 N_max) +
> P * 4 MiB + 24 MiB`. The operator kept F-216's total, 528,194,192 bytes at its
> named budget, on 2026-11-07, so the fixed constant for the binary, thread
> stacks and allocator slack is 24 MiB rather than F-216's 32 MiB, and the pool
> term fits inside the same total.

The kept-total sentence spans lines 203 to 204 (N6).

**F-216's formula and its term meanings** (`.claude/plans/F-216-design.md`,
lines 278 to 282, read this session):

> RSS_peak <= B + 4 \* S_max + P \* (2 \* S_max + 5 \* N_max) + 32 MiB
>
> `B` is the cache budget, `S_max` the largest posted file, `N_max` the largest
> frame in pixels, `P = 2` permits. Inside each permit, `2 * S_max` is the parse
> copy and the `U16` byte copy, and `5 * N_max` is 4 bytes of `Stored` scratch
> plus 1 grey byte. The constant covers the binary, thread stacks and allocator
> slack.

**F-227's cap and reservation** (`.claude/plans/F-227-design.md` item 7,
line 152, read this session):

> The scratch is reserved once for the whole pool, at most 4 MiB of `f32`, and
> never grows.

**F-227's ruling on naming terms** (`.claude/plans/F-227-design.md` S1,
line 516, read this session):

> F-216's bound gains one named term, `P * 4 MiB` for the pools, in
> `docs/lld/cache.md` with the reservation named, and in `pixel-pipeline.md`.
> The bound is not hidden in the 32 MiB constant.

**The pool's own documented rules**
(`crates/ocelli-pixel/src/auto_window.rs`, read in full this session). The cap
and the split, lines 20 to 29:

```rust
/// Samples read over one pool. Split equally over the declared frames.
pub const AUTO_WINDOW_SAMPLE_CAP: usize = 1 << 20;
/// Frames sampled from one series.
pub const AUTO_WINDOW_SERIES_FRAMES: usize = 16;

/// The highest sample each declared frame may contribute. The cap split, so
/// the pool's total never exceeds [`AUTO_WINDOW_SAMPLE_CAP`].
fn sample_budget(frames: usize) -> usize {
    AUTO_WINDOW_SAMPLE_CAP / frames
}
```

The reservation, lines 220 to 231:

```rust
        Ok(Self {
            // Plan item 7: the whole pool is reserved once, at most
            // AUTO_WINDOW_SAMPLE_CAP values and so at most 4 MiB of f32, and
            // never grows. A frame reads `len.div_ceil(stride)` samples, at
            // most its budget since `stride >= len / budget`, and at most
            // `frames` frames are added, so no push reaches past it.
            values: Vec::with_capacity(sample_budget(frames) * frames),
```

The stride rule, from `add_frame`'s doc, lines 233 to 239, with the
computation at line 264:

> Fold one frame. Its stride is
> `len.div_ceil(AUTO_WINDOW_SAMPLE_CAP / frames)`, so a frame at or under its
> budget is read exactly and a larger one is read from index 0 at a fixed step
> that depends on the size and the declared count only, never on content.

```rust
        let stride = stored.len().div_ceil(sample_budget(self.declared));
```

The leave-the-pool-unchanged contract, `add_frame`'s sentence at lines 247 to
248 (N1) and its truncate at lines 269 to 272:

> A refused frame leaves the pool exactly as it was, so the caller can skip it
> and continue with the next.

```rust
            if !value.is_finite() {
                self.values.truncate(mark);
                return Err(AutoWindowError::NonFiniteModality);
            }
```

**The stored-sample read the plan reuses**
(`crates/ocelli-pixel/src/stored_pixel.rs`, read this session).
`unpack`, lines 310 to 336, refuses before it writes and reads every sample of
one frame, `destination.len() == sample_count()`, with the source length
checked against `sample_count()?.checked_mul(bytes_per_sample)` with overflow mapped to FrameRead/LengthOverflow and then PreviewError::Decode at lines 320 to 326 before
the loop. The per-sample arithmetic is `StoredBits::stored_sample`, line 240,
public, whose doc cites PS3.3 C.7.6.3, and the container assembly is
`read_container`, line 339, `pub(crate)`.

**The DICOM sections the window already cites**
(`crates/ocelli-pixel/src/auto_window.rs` header, lines 2 to 11, and
`crates/ocelli-pixel/tests/auto_window.rs` header, lines 2 to 10, both read
this session): modality values PS3.3 C.11.1, the padding exclusion PS3.3
C.7.5.1.1.2, the LINEAR_EXACT window PS3.3 C.11.2.1.3.2. The strided read this
plan adds is the same PS3.3 C.7.6.3 stored-sample read `unpack` already makes.
**PS3.3 itself was not opened in this session** and no copy exists in the
tree. These sections are quoted from the tree's own citations and the F-227
plan, which the twenty-one S46 review passes validated
(`docs/sprints/AS_BUILT.md` lines 6085 and 6090).

**The filing smell, quoted.** S46 whole-sprint review pass 1, smell S5
(`.claude/reviews/S46-sprint-pass-1.md` line 35, read this session):

> **S5** `examples/folder-viewer/src/preview.rs` per-image auto window
> allocates a full frame outside the counted resident term. Needs a
> measurement at maximum frame size. Follow-up.

**The instrument.** `tools/bench` is HLD section 26's harness. The registry's
own rule (`tools/bench/subjects.json` `$about`, read this session) is that one
row per thing this project will ever measure exists from the moment the
measurement is defined, and that the definition is fixed so the landing story
cannot redefine it into something easier to take. The `viewer.resident_memory`
row (subjects.json lines 212 to 222) fixes that subject's workload and figure
and is not redefined here. Its runner is `measureResident`
(`tools/bench/src/viewer_work.mjs` lines 1113 to 1244), which builds the
release viewer binary and samples `ps -o rss=` every 20 ms (`rssKb`, lines 424
to 435). This story's runner does **not** sample. Per the round 3 D1 ruling
it starts each case's child under `/usr/bin/time -l` and reads the kernel
high-water mark, the integer on the `maximum resident set size` line, from
the child's exit. Verified on this session's darwin host: the line is
printed in bytes (checked by magnitude, `/bin/echo` at 1,196,032), the line
is printed for a child killed by SIGTERM, and `/usr/bin/time` neither
forwards SIGTERM nor prints when it is itself terminated, so the runner must
signal the viewer pid, found as the `time` child with `pgrep -P`. That is
why the runner repeats `startViewer`'s URL wait (viewer_work.mjs 370 to 405)
over the wrapper instead of calling it, and why F-216's own evidence
sentence, "RSS on this host behaves as a high-water mark" (F-216 plan line
282), already pointed this way. The scoped sampler of `viewer.colour_frame`
is `startRssSampler`
(`tools/bench/src/runners/viewer_colour_frame.mjs` lines 277 to 314), the
same 20 ms reading with failures counted, and it throws when no sample was
taken, which is the pattern this runner replaces with the HWM read.
`ensureReleaseBinary` (`viewer_work.mjs` 302 to 304) wraps
`ensureViewerBinary` (306 to 315, N7), which builds or locates the chosen
profile, and the runner records the returned path and its hash as the
binary identity. The harness's bound function is `serverRssBound`
(`viewer_work.mjs` lines 115 to 128), which F-227 already amended with the
pool term and which this story amends again. The fixture builder
`mono16Part10` (`viewer_work.mjs` lines 227 to 279) writes Bits Allocated 16,
Bits Stored 16 and High Bit 15, so the instrument's input is 16-bit as the
ruling requires, and `window: null` writes no window, no Window Center, no
Window Width and no VOI LUT Function. The harness asserts its
bound in `tools/bench/tests/viewer_work_test.mjs` lines 57 to 64, which
asserts `serverRssBound(0, 17400516, 8700000)` equals 259,758,560 with the
term arithmetic in the comment.

**The decode-only route's shape, read this session and re-cited per the
round 4 nitpicks.** `decode_for_value` (serve.rs 2034) is the `/value` and
`/measure` decode, run on a decode permit for a scheduled viewer
(serve.rs 2045 to 2086), and it never renders: its doc says the decode is
"the one `/preview` runs on a frame miss, with the same inflight charge
and sample buffer, and no grey" (serve.rs 2028 to 2033). The route is
`value_route` (serve.rs 1774, dispatched at 547). The `/value` post has
no body, the shape at serve.rs 5739: the bytes are the `/file` post's
`Held::File`, handed over as a `SharedBytes`, whose field is an
`Arc<PostedBytes>` (held.rs 209 to 212), and the `drop(bytes)` at
serve.rs 2069 drops that shared handle after the decode returns (N4), so
the file's bytes stay held by the cache through and after the decode.
The samples are claimed through `claim_sample_buffer` (serve.rs 2066),
which pops a free-list buffer keyed by exact length or lets the caller
allocate (`claim_buffer`, held.rs 1885 to 1904, `pop_free` 1926 to
1934), and in a fresh process the free list is empty (round 3 N1).
`decode_held` (preview.rs 804) hands the split-off pixel span to
`finish_decode` (preview.rs 818 to 832), whose monochrome path reaches
`held_from_samples` (preview.rs 950, called at 1055), `prepare_held`
(preview.rs 1099, called at 958) and so `file_window_of`'s call at
preview.rs 1203, the function defined at 1276, so the auto branch of a
no-window file runs on this route (N5). `decode_frame` (preview.rs
1880) borrows that span, `note_borrowed_decode` at 1902, so
`native_byte_slice` (preview.rs 1993, its borrowed arm 2004 to 2008)
never runs on this route and `fill_native_words` never runs either, and
`workspace.native` stays empty for this input (N2). The value reply is
`bare` JSON with the source token (serve.rs 1804 to 1812), and the
inspect reply is `inspect_route` (serve.rs 2182) over `kept_reply`
(2191) or `inspect_json` (2195), not `held_or_body_json`, which serves
`/headers` (2268) and `/conformance` (2303) (N3).

**cornerstone3D 5.8.2, the floor.** Verified this session (N4) in the main
checkout at
`/Users/atulsharma/Documents/projects/tensorbee/ocelli/tools/oracle/node_modules/@cornerstonejs`.
The worker path scans every decoded pixel for the fallback's inputs,
`@cornerstonejs/dicom-image-loader` `dist/esm/decodeImageFrameWorker.js`
line 42:

```js
    const { min: minBeforeScale, max: maxBeforeScale } = getMinMax(imageFrame.pixelData);
```

assigned to the image frame at lines 89 to 90:

```js
    imageFrame.smallestPixelValue = minAfterScale;
    imageFrame.largestPixelValue = maxAfterScale;
```

The non-worker path does the same scan,
`dist/esm/imageLoader/createImage.js` lines 222 to 224:

```js
                const minMax = getMinMax(imageFrame.pixelData);
                imageFrame.smallestPixelValue = minMax.min;
                imageFrame.largestPixelValue = minMax.max;
```

and the fallback itself, `createImage.js` lines 325 to 330 (N2):

```js
            if (image.windowCenter === undefined ||
                image.windowWidth === undefined) {
                const windowLevel = utilities.windowLevel.toWindowLevel(image.imageFrame.smallestPixelValue, image.imageFrame.largestPixelValue);
                image.windowWidth = windowLevel.windowWidth;
                image.windowCenter = windowLevel.windowCenter;
            }
```

`@cornerstonejs/core` `dist/esm/utilities/windowLevel.js`, lines 3 to 7 (N3):

```js
function toWindowLevel(low, high) {
    const windowWidth = Math.abs(high - low) + 1;
    const windowCenter = (low + high + 1) / 2;
    return { windowWidth, windowCenter };
}
```

So the floor claim, restated per D2: cornerstone's no-window fallback scans
every decoded pixel with `getMinMax`, over the array the decode already
produced, and allocates nothing frame-sized beyond that array. The window
itself is two numbers from `toWindowLevel`. **No full-frame allocation for
the window stands.** The scan itself is compute, not memory, and this story
prices memory. Ocelli's 1st to 99th percentile window is the declared,
measured divergence from that floor, filed as a viewer policy in
`examples/folder-viewer/src/more.html` (the comparison row at line 188, the
policy paragraph at line 480, both read this session). This story keeps the
divergence and prices its memory at the pool's own cost.

**The fresh-process derivation the instrument rests on.** One fresh release
viewer process per case, the windowed control in one and the no-window file
in another, each measured by POST /file then POST /value and stopped. The
two case files have exactly equal byte lengths, the no-window file padded
to the control's length with a Data Set Trailing Padding element, FFFC,
FFFC, after its Pixel Data, which `split_pixel_payload` keeps out of the
pixel span (pinned by `inspect_drops_the_pixel_payload`, preview.rs 4609 to
4644, the element at 4612 to 4617). Both processes run the same binary with
the same environment and the
same two-post sequence, so their allocation sequences are identical up to
the one place the files differ. Figures are growth over the resident set
before the measured post (S1), never live sets.

- **Decode phase, the measured posts, identical in both cases.** The
  file's bytes are the `/file` post's body, its declared length, about
  134.2 MB, 128 MiB of pixel data plus the Part 10 header, one fresh
  `reserve_exact` buffer per case (`exact_body`, serve.rs 3265 to 3269),
  held by the cache from the post onward: the `/value` post has no body,
  and the `drop(bytes)` at serve.rs 2069 drops only the decode's shared
  handle (round 4 N4), so the file's bytes are still held when the HWM is
  read. The pixels are `filledPixels(67,108,864, STORED)` with
  `STORED = 50` (viewer_work.mjs 18 and 210), no Pixel Padding Value,
  slope 1 and intercept 0 (round 4 D2). The samples are 134,217,728
  bytes, the frame's 67,108,864 samples of two bytes, and they are the
  one buffer a decode claims, reserved exactly and written by
  `prepare_samples`' resize (preview.rs 1072 to 1084): on this route
  through `claim_sample_buffer` (serve.rs 2066, held.rs 1713 to 1715), a
  pop from a free list keyed by exact length (`pop_free`, held.rs 1926
  to 1934) that is empty in a fresh process, so the buffer is a fresh
  allocation, identical in both cases (round 3 N1). The kept native copy
  is 0, because `decode_held` hands `finish_decode` the split-off pixel
  span (preview.rs 818 to 832) and `decode_frame` borrows it (preview.rs
  1880, `note_borrowed_decode` at 1902), so `native_byte_slice`
  (preview.rs 2004 to 2008) never runs (round 4 N2). Scratch is 0,
  nothing in the decode path touches it.
- **The difference, the no-window case only.** `file_window_of`'s auto
  branch runs only when every Window Center and Window Width slot is empty
  (preview.rs 1296), so only the no-window decode allocates the `Stored`
  vector, 67,108,864 samples of 4 bytes, 268,435,456 bytes (preview.rs
  1301), and the pool of one, 4,194,304 (auto_window.rs 226, reached
  through `auto_window` at preview.rs 1313 and auto_window.rs 671 to 679).
  Both are fully written. The vector is written by
  `vec![Stored(0.0); count]`, every element, so all 268,435,456 bytes of
  pages are resident. The pool is `Vec::with_capacity` (auto_window.rs
  226), so its pages are resident only when pushed, and `add_frame`
  pushes only samples that are neither stored zero nor padding
  (auto_window.rs 274 to 283): with the pinned content of round 4 D2
  every sampled value is a 50, excluded by nothing, and stride 64 gives
  1,048,576 counted values, so the pool's 4,194,304 bytes are written.
- **Why a fresh process needs no allocator argument.** In the no-window
  process nothing of the vector's size or larger has been freed before the
  decode: the larger earlier allocations are the file's bytes, about
  134.2 MB, and the samples, 134,217,728 bytes reserved exactly and
  written, and both are still held when the vector is allocated, while the
  parsed data set,
  the inspect and value replies and the allocator's own metadata are far
  smaller. There is no freed block to
  reuse, so no retention, purge or reuse claim is needed (round 3 D2).
  The allocator is recorded for the dependence it no longer carries: the
  pinned mimalloc, its version, its shared process-wide arenas, its
  first-fit very large search and its 1000 ms purge delay, cited in the
  round 3 amendment. A block over 32 MiB is not carved from a chunk at
  all: it is a singleton page sized `mi_slice_count_of_size(info_size +
  block_size)` (`c_src/mimalloc/v3/src/arena.c` 977 to 988, the slice
  count at 983, with `c_src/mimalloc/v3/src/bitmap.h` 19 to 24 naming the
  64 KiB slice), so the vector's 268,435,456 bytes span 4097 slices.
  Figures here are bytes of written pages, not chunk counts.
- **Peaks.** The windowed case's peak is the pre-post resident set plus
  the file's bytes and the samples. The no-window case's peak is that set
  plus the file's bytes, the samples, the vector and the pool. The
  pre-post sets are equal
  because the processes are identical up to the decode. The difference is
  the vector plus the pool, 272,629,760 bytes. The floor is the vector
  alone, 268,435,456: the pool's 4 MiB could in principle land in space a
  freed smaller block held, while nothing of the vector's size is ever
  freed before it. Slack is the observed difference minus the prediction,
  measured at run time and recorded, its plausible sources allocator
  metadata and page jitter, expected far below the resolution floor,
  never assumed.
- **Why the two case files have equal byte lengths.** The file's bytes
  are one fresh allocation of the declared length per case, read by the
  same route in the same order. Equal lengths make the two cases' body
  allocations identical in size and in sequence position, the same
  requests in the same order to the same pinned allocator, so the body
  cancels in the difference.

## What the specification does not cover

The HLD pre-sizes the render loop and F-216's formula counts each permit's
`Stored` scratch and grey. F-227 named the series pools as a term. Nothing in
the HLD, the F-216 formula or the F-227 term names the full-frame `Stored`
vector that `file_window_of` allocates for a per-image automatic window, and
nothing bounds it. F-227's review pass 19 nitpick N1 moved the series fold
onto the permit's own scratch, but the per-image route kept its own
full-frame allocation. This plan decides that shape and names where the
residual sits in the bound.

The specification also does not fix the measurement instrument for a
transient allocation inside a decode. Round 1 proposed a counting allocator
and the lead withdrew it (D1). Round 2 proposed a phase argument the render
phase defeats, and the lead ruled a prewarm (D1, round 2). Round 3 found
the body is not freed before the render, so the prewarm instrument cannot
reach its own floor, and ruled the decode-only route: one fresh viewer
process per case, the windowed control against the no-window case, the
kernel high-water mark of each process at exit, the difference their
figure. This plan names that instrument, with the derivation above: two
equal-length 8192 x 8192 16-bit files, one fresh release process per case,
POST /file then POST /value through `decode_for_value`, the no-window
process's HWM minus the windowed process's HWM, and round 4 D1 fixed the
run count at three paired runs per tree, with `s` fixed from the base runs
before the run it judges, and `sigma`, the larger spread, including the
judged tree's spread and bounded by the step 7 resolution re-check. The subject row is defined
here, in this plan, because the registry wants the row from the moment the
measurement is defined.

## Problem and reproducer

`examples/folder-viewer/src/preview.rs` `file_window_of` (the function begins
at line 1276), its auto branch at lines 1296 to 1315 (read this session). For
a monochrome file that stores no Window Center and Window Width, the route
unpacks the whole decoded frame into a fresh vector before the pool reads a
strided subset of it:

```rust
        let count = match description.sample_count() {
            Ok(count) => count,
            Err(_) => return (Err(PreviewError::Attribute), Err(PreviewError::Attribute)),
        };
        let mut stored = vec![Stored(0.0); count];
```

Line 1301 is the allocation. `count` is `sample_count()`, the whole frame. A
`Vec<Stored>` is 4 bytes per sample, `ocelli_core::Stored` being
`pub struct Stored(pub f32)` (`crates/ocelli-core/src/value.rs` line 16,
read this session), so the vector is exactly 4 bytes per pixel for a
monochrome frame. The pool that then reads it is a pool of one, `auto_window`
at `crates/ocelli-pixel/src/auto_window.rs` line 671, whose budget is the
whole cap, `AUTO_WINDOW_SAMPLE_CAP / 1` = 2^20 = 1,048,576 samples. The
vector is transient: it lives only inside `file_window_of`'s auto branch,
borrowed by `unpack` and by `add_frame`, dropped when the block returns.

**The largest frame the viewer admits.** `preview.rs` line 138,
`const MAX_PIXELS: u32 = 8_192 * 8_192;`, and `frame_parts` refuses only
`pixel_count > MAX_PIXELS` (line 856, read this session). So 8192 by 8192 =
67,108,864 pixels is admitted, and is the largest admitted frame. At that
frame the vector is 67,108,864 x 4 = 268,435,456 bytes, 256 MiB, allocated to
read 1,048,576 samples, 4 MiB, a factor of 64. The stride there is 64 and the
pool reads exactly its budget. Two decode workers, `P = 2`
(`schedule.rs` const at line 24, its doc calling it `P` at line 23), can run
two such decodes at once, 545,259,520 bytes of uncounted transient. At the
design frame `N_max` = 3000 x 2900 = 8,700,000 pixels
(`held.rs` line 478, `N_MAX_PIXELS` with its comment naming the bound's frame
at lines 476 to 477, read this session), the vector is 34,800,000 bytes,
33.2 MiB, per decode.

This allocation is outside every counted term. It is not the permit's
`Workspace.scratch`, which `workspace_bytes` charges
(`held.rs` lines 462 to 470, counting `scratch`, `native`, `grey` and
`colour` only, read this session). It is not charged by
`HeldFrame::charged_bytes` (`preview.rs` lines 724 to 735, the sample
capacity, the struct, the value facts and the colour recipe, read this
session). It is not the `P * 4 MiB` pool term, which names the series rounds'
reservations. It is not `inflight`, which counts body and sample bytes
(`memory_census`, `held.rs` lines 1111 to 1145, read this session). Verified
by reading each of those sites this session.

**Reproducer.** A synthetic 8192 by 8192 MONOCHROME2, 16-bit, one frame, Part
10 file with Rescale Slope 1 and Intercept 0 and no Window Center or Window
Width, posted as one body-form `POST /preview` on the scheduled server. The
release binary runs `Viewer::server` (`held.rs` 1029 to 1032), so the route
is `pooled_body_preview` on a decode permit (`serve.rs` 936 to 963 and 1084
to 1125, read this session), not the direct `preview_frame` path, which only
an unscheduled viewer takes (`serve.rs` 925 to 935). The vector depends on
the sample count, not the container width, so the figure is the same at 8
bits. Today the route's decode peak sits 272,629,760 bytes above the
resident set before the post, the vector's 268,435,456 plus the pool's
4,194,304, and drops both before the reply. The instrument measures the
same allocation through the decode-only route the round 3 ruling requires,
POST /file then POST /value, whose `decode_for_value` (serve.rs 2034) runs
the same `decode_held` and so the same `file_window_of`, with no grey
render (serve.rs 2028 to 2033). The test helper that builds this
shape of input is `grey_file_windowed(rows, columns, stored, false)`
(`serve.rs` line 6548 and the test module around it, read this session),
which writes a no-window monochrome 16-bit file of any u16 dimensions. The
bench fixture builder `mono16Part10` with `window: null` builds the same
shape for the instrument.

**Why this is a story.** S46 whole-sprint review pass 1, smell S5, quoted
above. The spike recurs on every decode of a no-window frame, so under scroll
and eviction it recurs per open, and the resident bound, a peak bound, must
account for it or the code must remove it.

## Scope, API and compatibility

**In scope.**

- One new public entry point in `crates/ocelli-pixel/src/auto_window.rs`,
  re-exported by the one-line addition to the crate's `pub use auto_window`
  list (`crates/ocelli-pixel/src/lib.rs` lines 23 to 25, read this session):

  ```rust
  pub fn auto_window_frame(
      source: &[u8],
      description: &StoredPixelDescription,
      byte_order: ByteOrder,
      modality: &ModalityTransform,
      padding: Option<StoredRange>,
  ) -> Result<AutoWindow, AutoWindowError>
  ```

  It computes `count = description.sample_count()?`, the stride
  `count.div_ceil(AUTO_WINDOW_SAMPLE_CAP)`, and feeds the pool the strided
  samples read straight from `source`, so nothing proportional to the frame
  is ever materialised. It reserves the pool of one, at most 2^20 values,
  4 MiB, exactly as `auto_window` does today. **The source length is checked
  against `sample_count()?.checked_mul(bytes_per_sample)` with overflow mapped to FrameRead/LengthOverflow and then PreviewError::Decode before the first container
  read**, and a source that is not one described frame is a new
  `AutoWindowError::FrameRead` variant. A `sample_count()` that fails maps to
  `FrameRead` too, with both causes named in the variant's doc (S1), and the
  viewer never reaches that case because `file_window_of` keeps its own
  check. Every other refusal is today's.

- A `pub(crate)` counted-sample core extracted from `add_frame`'s loop
  (`auto_window.rs` lines 264 to 286), so `add_frame` and the new entry
  share one exclusion and modality loop. Its iterator items are
  `Result<Stored, PixelError>`. **A mid-read `stored_sample` error flows to
  the truncate (N7):** on an `Err` item the core truncates the pool's values
  to the length recorded before the frame, the `mark` of line 265, and
  returns `FrameRead`, the same leave-the-pool-unchanged contract as
  `NonFiniteModality`, whose sentence is at lines 247 to 248 (N1). `add_frame`
  keeps its signature, its stride rule and its observable behaviour, wrapping
  its slice in infallible items. The series route and its tests are
  untouched.

- A `pub(crate)` strided container reader in
  `crates/ocelli-pixel/src/stored_pixel.rs`, beside `unpack`, sharing
  `read_container` and `StoredBits::stored_sample`. It is `pub(crate)`
  throughout (round 1 N6). It yields the stored samples at indices 0, stride,
  2 x stride over one described frame, checks the source length before any
  read, and never allocates.

- `examples/folder-viewer/src/preview.rs` `file_window_of` calls
  `auto_window_frame` in place of the vector, the `unpack` and the
  `auto_window` call. The frame route runs before the padding branch (S1):
  `padding.as_ref().ok().copied().flatten()` feeds the route, a `FrameRead`
  result returns `(Err(PreviewError::Decode), Err(PreviewError::Decode))`
  for **both halves** exactly where the unpack refusal stands today (lines
  1302 to 1307, ahead of the padding branch at 1312), and every other
  outcome is `padding.and_then(|_| route)` so an unreadable padding keeps
  its own refusal. A padding range that cannot be read still refuses this
  image's own window with `PreviewError::Window` and leaves the series
  window able to draw it.

- The measurement instrument of D1 and the round 3 ruling, in
  `tools/bench`: one new subject row in `tools/bench/subjects.json` and one
  new runner `tools/bench/src/runners/viewer_auto_window_peak.mjs` that
  reuses the harness's exported work, `ensureViewerBinary` (306 to 315, N7)
  and `mono16Part10` with `filledPixels(67,108,864, STORED)`, `STORED = 50`
  (viewer_work.mjs 18 and 210, round 4 D2), on the F-240 precedent recorded
  in the
  `viewer.colour_frame` row's note (subjects.json line 233), whose runner
  already ingests by POST /file and starts a child with
  `OCELLI_CACHE_MIB=512` asserted against `GET /held`. The row is written
  verbatim under the round 2 S5 ruling, in the section below. The runner
  builds the release binary, records
  its path and hash as the binary identity, writes the two equal-length
  8192 x 8192 MONOCHROME2 16-bit Part 10 files of the derivation, the
  control with Window Center 40 and Window Width 400 LINEAR and the
  no-window file padded to the control's exact byte length with the
  pinned trailing padding element, and
  asserts their byte lengths are equal before any child starts, and then
  runs one fresh viewer child per case: the child is `/usr/bin/time -l`
  wrapping the binary with `OCELLI_PORT: 0` and `OCELLI_CACHE_MIB=512`, the
  runner waits for the URL on stdout exactly as `startViewer` does
  (viewer_work.mjs 370 to 405), reads the actual budget from `GET /held`
  and asserts it agrees (serve.rs 876 to 877), posts the case file as one
  body-form POST /file and takes the id from `X-Ocelli-File`, asserting
  `X-Ocelli-Held: 1` (serve.rs 2148 to 2160, the colour_frame runner's
  `holdFile` shape), then
  posts one POST /value naming that id with `X-Ocelli-Points: 1,1` and an
  empty body (the shape at serve.rs 5739) and one POST /inspect by id over
  `inspect_route` (serve.rs 2182), and
  stops by sending SIGTERM to the viewer pid, found as the `time` child
  with `pgrep -P`, because `/usr/bin/time` neither forwards the signal nor
  prints when itself terminated, verified this session. Every exit path of
  the runner, including the URL-timeout and reserved-port rejection
  branches `startViewer` models (viewer_work.mjs 378 to 383 and 389 to
  395), signals the viewer pid, never `time`'s own, and confirms it is
  gone before reporting (round 4 S4). On a `pgrep -P` count other than
  one it signals every `pgrep -P` child of the `time` pid and confirms
  none remains before reporting (round 5 N6). It then reads the
  integer on the `maximum resident set size` line from the `time` stderr
  pipe, which also carries the viewer's own stderr, so the line is matched
  by name and parsed exactly once after the child exits, darwin printing a
  `peak memory footprint` line beside it, in bytes on darwin, and reports
  both
  cases' HWM lines and their difference. The parser and the criteria
  checks are exported pure functions so
  `tools/bench/tests/viewer_auto_window_peak_test.mjs` can exercise them
  without a child (round 4 S3). The validity criteria of D4, completed per
  round 4 S1, are
  asserted per case and the run fails without a figure if any is unmet.
  The RED runs, three paired runs on the base tree,
  and the GREEN runs, three on the changed tree, are all recorded, with the
  runner's exit statuses.

- The bound statement and the named term in `docs/lld/cache.md`, the memory
  paragraphs of `README.md` and `examples/folder-viewer/src/use.html`, the
  LLD's automatic-window section, `docs/lld/benchmarks.md`'s folder-viewer
  section and `pet_no_window` paragraph (D4), the harness's `serverRssBound`
  (`viewer_work.mjs` lines 115 to 128) with its doc comment, and the bound
  test in `tools/bench/tests/viewer_work_test.mjs` lines 57 to 64 (D4),
  which must carry the same term change the LLD states.

**Explicit non-goals.**

- The window's values. `AutoWindow` is bit-for-bit what it is today, on every
  frame size. The 1st to 99th nearest-rank percentile rule, the margin check
  and the search are untouched.
- The series route. `fold` keeps unpacking into the permit's own scratch and
  `add_frame` keeps its slice stride. F-227's counted term is unchanged in
  mechanism, only its stated worst case widens, under Open questions.
- The pool's reservation size. 2^20 values stays the named unit for series
  and per-image pools alike.
- The wasm session and `@ocelli/core`. No auto window exists there today:
  the only `auto_window` and `AutoWindowPool` references in `crates/` are
  inside `ocelli-pixel`, its module, its re-exports and its own tests, and
  there are none in `packages/` or `crates/ocelli-wasm/src` (grepped this
  session, no matches outside `crates/ocelli-pixel`).
- `GET /held` and the census fields. The transient is invisible to them
  before and after, and the bound names it instead.
- `viewer.resident_memory`'s definition. Its workload is fixed in
  subjects.json and is not redefined here.

**Compatibility.** `AutoWindowError` gains one variant. It is a plain public
enum (`auto_window.rs` lines 163 to 185, no `non_exhaustive`, read this
session), so this is a visible addition. Nothing in the tree matches
`AutoWindowError` variants today (grepped this session, no matches outside
`crates/ocelli-pixel`), so the viewer's `FrameRead` match is the first.
`auto_window(&[Stored], ..)` keeps its signature and its tests. The page
sees no new token, header or field. The reply bytes of an auto-window file
are unchanged, AC9.

## The new subject row, verbatim (round 2 S5, amended round 4)

```json
{
  "id": "viewer.auto_window_peak",
  "title": "Kernel peak resident set size difference between a no-window decode and its windowed control, one fresh process per case",
  "definition_hld": "23-performance-rules.md section 26, 17-cache-and-allocation.md section 20",
  "definition": "Three paired runs on the base tree and three on the changed tree, all recorded. One pair is two runs, one per case. Each run builds the release viewer binary, records its path and hash, writes its 8192 by 8192 MONOCHROME2 16-bit Explicit VR Little Endian Part 10 file with Rescale Slope 1 and Intercept 0, pixels filledPixels(67108864, 50) and no Pixel Padding Value, and starts one fresh viewer child under /usr/bin/time -l with OCELLI_CACHE_MIB=512, the actual budget read from GET /held and asserted to agree. The windowed control carries Window Center 40 and Window Width 400 LINEAR. The no-window case carries no window and is padded to the control's exact byte length with a Data Set Trailing Padding element, FFFC,FFFC, appended after its Pixel Data, explicit VR little endian, VR OB, 2 reserved zero bytes and a 4-byte length, 24 zero bytes of payload, the 36 bytes the two window elements and the VOI function span. Each run posts the case file as one body-form POST /file, asserts X-Ocelli-Held: 1, takes the id from X-Ocelli-File, posts one POST /value naming that id in X-Ocelli-File with X-Ocelli-Points 1,1 and an empty body, posts one POST /inspect by id, and reads GET /held. The run then sends SIGTERM to the viewer child's pid, found as the single pid pgrep -P prints for the time child, any other count signalling every pgrep -P child of the time pid and confirming none remains before reporting (round 5 N6), and the recorded per-case figure is the integer on the maximum resident set size line of /usr/bin/time -l, in bytes on darwin, matched by name and parsed exactly once, darwin printing a peak memory footprint line beside it. The recorded value is the no-window case's figure minus the windowed control's. Validity is mechanical and fixed in advance: the two files' byte lengths are equal and asserted before any child starts, GET /held before the /file post reports files 0, frames 0, used 0, inflight 0, and the viewer pid found as the time child's single pgrep -P result is new among the session's cases, pgrep -P returns exactly one pid, the /file post answers X-Ocelli-Held: 1, a 200 with held 0 when the cache refuses, every post answers 200, the /value post answers X-Ocelli-Source: decoded, the /inspect post answers empty windowCenter and windowWidth for the no-window case and the stored 40 and 400 for the control, the /held budget agrees, the binary identity is recorded, the child ends by the runner's SIGTERM with time's command terminated abnormally line present and the viewer having answered the last GET /held, the maximum resident set size line is parsed exactly once, and sysctl kern.memorystatus_vm_pressure_level is 1 before and after each case, and the no-window file's trailing padding element has the pinned shape, explicit VR little endian, tag FFFC,FFFC, VR OB, 2 reserved zero bytes, a 4-byte length and 24 zero bytes of payload (round 5 N4). A run that fails any criterion reports no figure. Neither peak carries a threshold.",
  "unit": "bytes",
  "dimensions": ["host", "profile"],
  "tiers": ["C"],
  "subject_story": "F-277",
  "feeds": ["F-277"],
  "note": "An increase is worse. The decode-only /value path runs decode_for_value, serve.rs 2034, the decode that is the one /preview runs on a frame miss and no grey, so the only allocation difference between the two fresh processes is file_window_of's auto branch, the Stored vector of 268,435,456 bytes and the pool of one of 4,194,304, predicted 272,629,760 on the base tree, the vector's floor 268,435,456. The slack s is fixed from the base runs before the run it judges, and sigma, the larger spread, includes the judged tree's spread and is bounded by the step 7 resolution re-check: three paired runs per tree, all recorded, s the largest of the absolute deviations of the base differences from 272629760, sigma the larger over the two trees of max minus min of the difference across that tree's three runs. The floor applies to every base run, and the changed tree passes when every changed difference is at most 4194304 plus s plus sigma. The instrument resolves the named one-byte-per-pixel mutant, residual about 71303168, when 2 times s plus 2 times sigma is under 67108864, the mutant's figure carrying the same systematic offset s, and the smallest residual above the pool the instrument detects is 2 times s plus 2 times sigma (round 5 N1). A base difference at or above 339738624, the prediction 272629760 plus half the re-parse's 134217728, is invalid and goes back to the coordinator (round 5 D1), and so does a slack the instrument cannot resolve. A valid base run under the floor is a derivation failure recorded for the coordinator, never repeated. Never redefined to a weaker threshold."
}
```

The runner file is `tools/bench/src/runners/viewer_auto_window_peak.mjs`, the
id with dots replaced by underscores per the registry's `$fields`.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `file_window_of` auto branch, `preview.rs` lines 1296 to 1315 | `auto_window_frame`, new, `ocelli-pixel` | Monochrome, no file window, padding already read by F-210's `stored_padding` and narrowed by `stored_range` (`preview.rs` lines 1198 to 1202, read this session), its own `sample_count` check kept ahead of the route (S1) | `HeldFrame.auto` as today, `Result<AutoWindow, PreviewError>`, same refusal tokens, `PreviewError::Decode => "decode"` at `preview.rs` line 339 |
| `auto_window`, `auto_window.rs` line 671 | unchanged pool of one over a slice | Library callers and the equivalence tests | unchanged `AutoWindow` |
| `AutoWindowPool::add_frame`, `auto_window.rs` line 249 | unchanged signature, refactored onto the shared counted core | Series fold, `series_window.rs` line 338 | unchanged, stride rule intact |
| `select_window`, `preview.rs` line 1619 | unchanged | reads `held.auto` | unchanged `AutoSource::Image` label and numbers |
| `GET /held`, `held.rs` `memory_census` | unchanged | no new field | unchanged |
| `viewer.auto_window_peak`, the new runner `tools/bench/src/runners/viewer_auto_window_peak.mjs` | `decode_for_value` (serve.rs 2034) reached by POST /file then POST /value, plus POST /inspect by id over `inspect_route` (serve.rs 2182) and `GET /held` | one fresh release child per case under `/usr/bin/time -l` with `OCELLI_CACHE_MIB=512`, the completed D4 validity criteria asserted per case (round 4 S1), every exit path signalling the viewer pid (S4) | three paired HWM differences per tree in bytes, `s` and `sigma`, or no figure when a criterion fails |
| `tools/bench/tests/viewer_auto_window_peak_test.mjs`, new (round 4 S3) | the runner's exported pure parser, criteria checks and threshold arithmetic | captured stderr sample and recorded case objects, no child, no browser, no GPU | each failing criterion red, the parsed-once rule, hand-computed threshold and bound cases for a base run below the prediction in absolute value, the changed tree carrying the larger spread, one base run under the floor failing while others pass, and a base difference at or above 339,738,624 invalid, a base-only case where `2 * s + 2 * (base spread)` reaches 67,108,864 and returns to the coordinator, and a case whose base spread passes the early check but whose changed-tree spread fails the step 7 re-check, which reports no AC2 verdict (round 5 S1), plus criteria checks over recorded case objects with statuses, headers, pgrep output and sysctl readings beside the stderr sample (round 5 N5, round 5 D1) |
| `docs/lld/cache.md` bound statement | this story's completion step | names the per-image pool term | bound text updated |
| `serverRssBound`, `viewer_work.mjs` lines 115 to 128 | this story's bound edit | the harness reports against the revised formula | `rss_bound_bytes` and `thresholds_met` move with the operator's answer |
| `tools/bench/tests/viewer_work_test.mjs` lines 57 to 64 | this story's bound test edit | the asserted figure follows the formula under the operator's answer | 259,758,560 under (a), 268,147,168 under (b) |
| `docs/lld/benchmarks.md` folder-viewer section | this story's completion step | one sentence after the kept five-subject sentence at 693 to 695, and the term sentence | `viewer.auto_window_peak` named beside F-216's five subjects, the `pet_no_window` paragraph carries the term |

Units, rounding and selection stay where they are: the pool owns sampling and
exclusions, `finish` owns the ranks and the search, the viewer owns only
which route it asks. No policy moves.

## State transitions and invariants

Not applicable, the work is stateless. `auto_window_frame` is a pure function
of its arguments and the pool is created and consumed inside it. The
invariants that span consumers are the ones this story must not disturb, and
the tests watch them: the pool never holds more than 2^20 values
(`auto_window.rs` reservation comment, lines 221 to 226), a refused frame
leaves the pool exactly as it was (the sentence at 247 to 248 and the
truncate at 269 to 272), and a padding range that cannot be read refuses the
per-image window while leaving the series window able to draw the image
(`preview.rs` comment at lines 1308 to 1311).

## Ownership, commit and recovery

Not applicable, stateless. The one owned resource is named for the record:
the pool of one is allocated inside `auto_window_frame`, is committed to
nothing, and is dropped with the call frame. There is no side effect before
or after it, no device, no setter and no cache entry. An identical repeated
request recomputes the same window and allocates the same 4 MiB reservation,
which is today's behaviour for `auto_window` and stays it.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | The instrument measures the per-image auto window's own transient at the largest admitted frame through the decode-only route: one fresh release viewer process per case, a windowed control file against an equal-length no-window file, each process started under `/usr/bin/time -l` with `OCELLI_CACHE_MIB=512`, each measured by one body-form POST /file then one POST /value through `decode_for_value` (serve.rs 2034, the decode that is the one `/preview` runs on a frame miss and no grey), each figure that process's kernel high-water mark at exit, the difference the no-window figure minus the windowed figure. The run count is fixed in advance, round 4 D1: three paired runs on the base tree, all three differences recorded. The fresh-process derivation makes the difference the transient: the auto branch runs only when the window slots are all empty (preview.rs 1296), so only the no-window decode allocates the vector of 268,435,456 (preview.rs 1301) and the pool of one of 4,194,304 (auto_window.rs 226), and in a fresh process nothing of the vector's size is freed before it. On the base tree every one of the three differences is at least 268,435,456 bytes, the vector alone, with 272,629,760 predicted. Validity is mechanical and fixed in advance (round 3 D4 completed per round 4 S1): the two files' byte lengths are equal and asserted before any child starts, `GET /held` before the /file post reports files 0, frames 0, used 0, inflight 0, and the viewer pid found as the `time` child's single `pgrep -P` result is new among the session's cases, `pgrep -P` returns exactly one pid, any other count signalling every `pgrep -P` child of the `time` pid and confirming none remains before the runner reports (round 5 N6), the /file post answers `X-Ocelli-Held: 1`, a 200 with held 0 when the cache refuses (serve.rs 2148 to 2160), every post answers 200, the /value post answers `X-Ocelli-Source: decoded`, the /inspect post answers empty `windowCenter` and `windowWidth` for the no-window case and the stored 40 and 400 for the control, the /held budget agrees, the binary identity is recorded, the child ends by the runner's SIGTERM with time's `command terminated abnormally` line present and the viewer having answered the last `GET /held`, the `maximum resident set size` line is parsed exactly once beside darwin's `peak memory footprint` line, `sysctl kern.memorystatus_vm_pressure_level` is 1 before and after each case, and the padding element is the pinned 12-byte header plus 24 zero bytes (round 4 S1). A base difference at or above 339,738,624 is invalid and returned to the coordinator, the bound fixed before the run, 272,629,760 plus half the re-parse's 134,217,728, the re-parse shape of preview.rs 818 to 835 adding about 134,217,728 in the no-window case only (round 5 D1). A valid base run under the floor is recorded and returned to the coordinator as a derivation failure, never repeated and never tuned | The new runner `viewer_auto_window_peak.mjs` on the unmodified tree first, three paired runs, all six cases' HWM lines, the criteria and the runner's exit statuses recorded | Measuring both cases in one process through the render route, whose control's render phase holds the body, the samples and a fresh grey above its decode phase because `drop(body)` only sends the bytes (serve.rs 1106, `BodyHome::drop` 1062 to 1070, `retire_bytes` schedule.rs 549 to 554) and `drain_retired` frees them only after `job()` returns (schedule.rs 500 to 505), which corrects the base difference to about vector + pool - grey = 205,520,896 and makes the floor unattainable, or recording the predicted 272,629,760 without the runs | implementation |
| AC2 | The same instrument after the change, three paired runs on the changed tree, all recorded (round 4 D1). `s` is fixed from the base runs before the run it judges, and `sigma`, the larger spread, includes the judged tree's spread and is bounded by the step 7 resolution re-check: `s` is the largest of `|D_base,i - 272,629,760|` over the three base runs of AC1, and `sigma` is the larger, over the two trees, of max minus min of the difference across that tree's three runs. AC2 passes when every `D_changed,i <= 4,194,304 + s + sigma`. `s`, `sigma` and all six differences are reported with the record (round 1 N9). The smallest residual above the pool the instrument detects is `2 * s + 2 * sigma` (round 5 N1). The named mutant it must reject is a one-byte-per-pixel copy, 67,108,864 bytes at 8192 squared, which with the pool predicts 71,303,168, so the instrument resolves it whenever `2 * s + 2 * sigma < 67,108,864`, derived from `71,303,168 - s - sigma > 4,194,304 + s + sigma`, the mutant's figure carrying the same systematic offset `s`. If the measured `2 * s + 2 * sigma` reaches 67,108,864, the instrument cannot resolve the named mutant, and the measurement with its numbers goes back to the coordinator | The runner re-run green on the changed tree, three paired runs, `s` and `sigma` computed from the six recorded differences and reported | A fix that leaves any frame-proportional copy, a second unpack, a clone of the samples, or a scratch that still grows with the count, any of which lands at or above the named mutant's 67,108,864 and so moves the difference by at least that much, and the named mutant itself, run once per round 4 S2 and recorded red | implementation |
| AC3 | For synthetic frames of 1, 2, 999, 2^20 - 1, 2^20, 2^20 + 1, 1,500,000 and 3,000,000 stored samples, across 8-bit, 16-bit and 32-bit containers and both byte orders (D6), with stored zeros, a padding range, a non-identity rescale, and each of `Percentile`, `Constant` and `Background` exercised, `auto_window_frame` returns an `AutoWindow` whose f32 fields `center`, `width`, `low` and `high` are equal by `to_bits` (round 1 N8) and whose `counted`, `frames` and `basis` are equal, to `auto_window` over the whole-frame slice | Library property test over that size and container set, in a new `crates/ocelli-pixel/tests/auto_window_frame.rs` | A route-specific error only (D2, D6): a stride off by one, reading from index 1, a floor stride, a byte offset not stepped by `stride * bytes_per_sample`, or a wrong byte order passed to `read_container`, any of which moves the percentiles or the counted values the `to_bits` equality reads | implementation |
| AC3b | One hand-computed expected window for a frame over the cap (D2): 1,048,577 stored samples, all `Stored(100.0)`, identity modality, no padding. The stride is `1,048,577.div_ceil(2^20)` = 2, the reads are indices 0, 2, 4, up to and including 1,048,576, so `1,048,577.div_ceil(2)` = 524,289 counted values. The percentiles are equal, so the basis is `Constant`, centre 100, width 1, `low` = `high` = 100. `counted` = 524,289 discriminates a stride of 1 (1,048,577) or 3 (349,526) and an offset of 1 (524,288) | The same new test file, expected value written from the rule before the code, watched red, then green | A wrong stride or a wrong offset, each of which moves `counted` away from 524,289 (D5) | implementation |
| AC4 | The samples the frame route reads are `count.div_ceil(count.div_ceil(2^20))`, which is at most 2^20 for every count, asserted at the boundary sizes, and at the largest admitted frame's count by arithmetic, stride 64 and kept 1,048,576, without materialising that frame, and the pool's reservation stays at most 2^20 values by the existing `assert_scratch_bounded` pattern (`auto_window.rs` line 695) | Unit test at 2^20 - 1, 2^20, 2^20 + 1, the stride arithmetic at count 67,108,864, and the reservation capacity after each add, in `auto_window.rs`'s own test module where `capacity()` is visible | A stride rule that can read past the cap, for example `len / (cap + 1)`, or a reservation that grows on push | implementation |
| AC5 | The strided reader's hand-computed fixture, covering 8, 16 and 32-bit containers (round 1 S2), little-endian and big-endian, signed and unsigned, High Bit masking, sign extension from Bits Stored - 1, stride 3 over 10 samples, with the exact expected `Stored` values shown working in a comment, citing PS3.3 C.7.6.3. Worked instance at 16-bit LE, Bits Stored 16: 02 01 at bytes 0 to 1, 04 03 at bytes 6 to 7, 06 05 at bytes 12 to 13 and 08 07 at bytes 18 to 19, so the strided reads at indices 0, 3, 6 and 9 give 258, 772, 1286 and 1800, the container at index 3 starting at byte 6 | Fixture in `crates/ocelli-pixel/src/stored_pixel.rs`'s test module, beside `every_container_width_and_byte_order_reaches_the_same_stored_value` (line 456), written before the reader, watched red, then green | A reader that ignores byte order at the stride, masks with Bits Allocated instead of Bits Stored, or extends the sign from the wrong bit, and a container width the reader mis-assembles at 8, 16 or 32 bits | implementation |
| AC6 | Refusals are unchanged at the page: a short or long source refuses before any value is written and maps to `PreviewError::Decode` for both halves, a window refusal maps to `PreviewError::Window`, an attribute refusal to `PreviewError::Attribute`, the same tokens `file_window_of` returns today. The unreadable-padding plus short-source combination refuses with `Decode`, because the length check precedes the padding branch (S1), as the unpack does today at lines 1302 to 1307 ahead of line 1312. `file_window_of` itself is tested directly in `preview.rs`'s test module with a short slice and an `Err` padding (S2). At the reader, a short source refuses before any container is read, asserted with the `wrong_lengths_are_refused_before_output_mutation` pattern (`stored_pixel.rs` line 411) Also pass a valid description of2^31 by2^31 pixels in a32-bit container and an empty source: checked byte multiplication refuses before any read, leaves output and pool capacity/content unchanged, and maps to FrameRead. This uses no huge allocation. | Unit tests through `preview_frame` on files built for the cases in `serve.rs`'s test module where `grey_file_windowed` lives, the direct `file_window_of` tests in `preview.rs`'s test module, the reader-level refusal test in `stored_pixel.rs`'s test module, and the existing viewer refusal tests green unchanged | A new error token reaching the page, a partial write before a refusal, a source-length check that happens after the first read, which the reader-level test rejects, or a padding refusal that masks a short source | implementation |
| AC7 | The series route is untouched: `fold` still unpacks into the permit's own scratch, `add_frame` still strides a slice by its documented rule, and F-227's suite, `the_series_window_is_not_recomputed_per_preview` (`serve.rs` line 7668, verified this session) among it, passes without edit, with `crates/ocelli-pixel/tests/auto_window.rs` byte-identical to the base commit (D2) | The existing tests green unmodified, `git diff --exit-code` on that path, and the diff review confirming no edit to `series_window.rs` or to `add_frame`'s stride rule | Switching the fold to the new route and silently moving the permit term's accounting, editing `add_frame`'s stride rule, which F-227's stride and reserve tests catch, or mutating the shared core, which the unedited F-227 fixtures catch | implementation |
| AC8 | The bound names the memory: `docs/lld/cache.md` states that series rounds and per-image decodes each hold one auto window pool of at most 4 MiB, at most `2 * P` of them at once, and states the fixed constant per the operator's answer under Open questions. `README.md` and `examples/folder-viewer/src/use.html` carry the same statement in their memory paragraphs. `docs/lld/benchmarks.md` keeps its five-subject sentence at lines 693 to 695 as F-216's own record and gains one sentence after it naming `viewer.auto_window_peak`, and its `pet_no_window` paragraph at lines 735 to 740 carries the term and constant the answer fixes (D4, round 5 S3). `serverRssBound` carries the same formula, and `tools/bench/tests/viewer_work_test.mjs` lines 57 to 64 assert it: the figure stays 259,758,560 under (a), because the widened term and the dropped constant cancel, and becomes 268,147,168 under (b) | Review of the three documents, the two harness files and the implemented reservation against the operator's answer | Hiding the new memory inside the constant without naming it, which F-227's S1 ruling refuses, stating a worst case the scheduling cannot reach, or a harness formula and its test that no longer match the LLD | integrated |
| AC9 | The page sees no change: an auto-window file of any size draws the same grey bytes and answers the same `X-Ocelli-Auto-Window: image` as before the change (`serve.rs` line 122 documents the series, image, none values) | One byte-comparison of a fresh decode before and after the change on a no-window file, `the_route_labels_the_automatic_window_per_image` (`examples/folder-viewer/tests/preview.rs` line 9080, read this session) green unmodified, and the browser per-image label cases green unmodified: `starvedProblems` and `refusedProblems` in `examples/folder-viewer/tests/browser/auto.mjs` (lines 382 to 388 and 820 to 825, read this session) | A change that alters the drawn bytes or the reply header | implementation |
| AC10 | The resident bound is re-reported: `viewer.resident_memory` on the equipped host, release build, `pet_no_window` included, peak reported against the revised `serverRssBound` the story writes, 528,194,192 or the operator's revised total from Open questions | `bin/ocelli.sh bench viewer.resident_memory`, the F-216 host class, record key `darwin|27.0.0|arm64|Apple_M4_Max|16|51539607552` (`docs/sprints/AS_BUILT.md` line 6095, read this session) | Claiming the bound from a busy-host run, which `docs/sprints/CURRENT_SPRINT.md` rules an observation, not a pass. F-227's own AC17 record states the host was not idle and thresholds were met under that load | external |

AC1 is the measurement the story asks for and it precedes the change. AC2,
AC3, AC3b, AC4 and AC5 are its bound, equivalence, hand-computed window,
limit and fixture. AC10 is the only external row and follows the observation
rule when the host is not idle.

## Approach

The smallest implementation in terms of the transcribed source. The RED
runs are first (round 1 N5), three paired runs on the base tree per round
4 D1.

1. Write the instrument: the subject row of the round 2 S5 ruling, as
   amended in rounds 4 and 5, and the runner, per AC1,
   with its pure parser, criteria checks and threshold arithmetic exported
   for the test file of round 4 S3. Run it on the base tree, three paired
   runs, and record all three RED differences with every case's HWM
   lines, the criteria and the runner's exit statuses. This is the
   semantic red of the story, observed before any code changes. A run
   whose criteria fail reports no figure and is repaired as an instrument
   defect. A valid run under the 268,435,456 floor is a derivation
   failure, recorded and returned to the coordinator, never repeated and
   never tuned. A base difference at or above 339,738,624 is invalid and
   returned to the coordinator the same way, the bound fixed before the
   run, 272,629,760 plus half the re-parse's 134,217,728 (round 5 D1).
   Step 1 records `s` and the base spread only: `s` is the largest of
   `|D_base,i - 272,629,760|` over the three base runs and the base
   spread is their max minus their min, all per round 4 D1. Its early
   check is `2 * s + 2 * (base spread) < 67,108,864` (round 5 S1),
   because `sigma` is the larger of the two spreads and the changed
   tree's runs do not exist yet. If the early check fails, the numbers
   go to the coordinator.
2. Write the fixture of AC5 and the equivalence set of AC3 against
   `auto_window` over whole-frame slices, which is today's behaviour and the
   reference, and the hand-computed window of AC3b. The reference half
   passes against the current code at once. The frame route's half does not
   compile until step 5, which is scaffold absence, not semantic red.
3. Extract the counted-sample loop of `add_frame`
   (`auto_window.rs` lines 264 to 286) into a private method that takes an
   iterator of `Result<Stored, PixelError>` plus the count, keeping the
   truncation-on-refusal behaviour of lines 269 to 272 and extending it to a
   mid-read error (round 1 N7). Re-add the stride in `add_frame` as
   `stored.iter().step_by(stride).map(Ok)`. Existing tests stay green
   unmodified.
4. Add the `pub(crate)` strided reader to `stored_pixel.rs`, sharing
   `read_container` and `StoredBits::stored_sample`, checking the source
   length against `sample_count()?.checked_mul(bytes_per_sample)` with overflow mapped to FrameRead/LengthOverflow and then PreviewError::Decode before the first read.
   Watch AC5 pass.
5. Add `auto_window_frame` and the `FrameRead` variant, and the one-line
   re-export. It builds the pool of one, computes the stride from the cap,
   feeds the strided reader to the shared core, and finishes. Watch AC3,
   AC3b and AC4 pass.
6. Point `file_window_of` at it, with the length check before the padding
   branch and the `FrameRead` to `Decode` mapping for both halves, and write
   the direct `file_window_of` tests of S2 beside the route tests. Watch
   AC6 and AC9 pass and the existing viewer suite stay green.
7. Run the instrument of AC2 on the changed tree for GREEN, three paired
    runs, compute the changed-tree spread, set `sigma` to the larger of
    the two spreads, and re-check `2 * s + 2 * sigma < 67,108,864`,
    sending the numbers to the coordinator if it fails, all before the
    AC2 threshold check and the mutant run (round 5 S1). Then check
    every `D_changed,i <= 4,194,304 + s + sigma` against the base runs'
    `s` and that `sigma`. Then the named mutant of round 4 S2, once: a
    `Vec<u8>` of `count` bytes, every byte written, kept alive across
    `auto_window_frame`, never an `alloc_zeroed` buffer left untouched.
    AC2 must go red on it. Revert it and record the result. Then the
    remaining mutation controls: a
    route-specific
    constant, for example the stride's divisor, a mask width or the container
    byte order, must send AC3 or AC5 red, and a core mutation, for example
    dropping the stored-zero exclusion, must send the unedited F-227 fixtures
    red. Revert each.
8. Write `tools/bench/tests/viewer_auto_window_peak_test.mjs` per round 4
   S3 and register it in `bin/ocelli.sh`'s bench list. Watch it pass, and
   watch each of its failing-criterion cases red by feeding it a sample
   that violates that criterion.
9. The documents of AC8, the `serverRssBound` edit and its test, then AC10
   when a host is available.

Rejected alternatives, with the measured numbers, on the N_max figures
(round 1 S3).

- **Count the vector in the resident term and change nothing.** At the
  design `N_max` = 8,700,000 pixels the vector is 34,800,000 bytes, 33.2
  MiB, per decode, and two concurrent decodes hold 77,988,608 bytes
  including their pools, which would raise the kept total from 528,194,192
  to 606,182,800. At the largest admitted frame the transient is
  272,629,760 bytes per decode and 545,259,520 for two. Pricing avoidable
  waste into a clinical memory bound, with an oversized-frame carve-out of
  that size, is the wrong direction when the waste is removable in this
  story's size.
- **A counting `GlobalAlloc`.** Withdrawn by the round 1 D1 ruling. It needs
  `unsafe`, which the workspace forbids and
  `scripts/unsafe_allowlist_check.py` refuses, and a new dependency. The
  harness instrument measures the same transient through the process's own
  peak, with no allocator and no unsafe.
- **Extending `viewer.resident_memory`'s workload with the 8192 file.** Its
  definition is fixed in subjects.json so that the landing story cannot
  redefine the measurement, and F-216's recorded baseline under the same
  host key would become incomparable. A separate row, defined here, keeps
  the F-216 figure comparable.
- **A strided `unpack` into a capped scratch vector** in the viewer, at most
  2^20 values, passed to the unchanged `add_frame`. Per decode this holds
  scratch and pool together, 8 MiB, and the worst case with the series
  pools is 24 MiB, 16 MiB over today's named term, leaving the fixed
  constant at 8 MiB after absorption, thinner than the binary, two worker
  stacks and allocator slack it must cover. The iterator route removes the
  scratch entirely and halves the new term.
- **Reading the strided containers in the viewer** from public
  `StoredBits::stored_sample` and a re-assembled container read. That puts a
  second copy of the PS3.3 C.7.6.3 container read outside the crate that
  owns it. The reader belongs beside `unpack`.
- **Feeding `add_frame` in chunks.** Its stride comes from the input length,
  so chunked input changes which samples are read. The stride rule would
  have to be replicated in the caller, a second copy of the rule.
- **Measuring both cases in one process through the render route,** the
  round 1 and 2 instruments. Round 3's correction defeats it: the body is
  not freed before the render, because `drop(body)` only sends the bytes
  (serve.rs 1106, `BodyHome::drop` 1062 to 1070, `retire_bytes`
  schedule.rs 549 to 554) and `drain_retired` frees them after `job()`
  returns (schedule.rs 500 to 505), while `render_capped` (serve.rs 1109)
  runs inside that job. The control's render phase therefore holds the
  body, the samples and a fresh grey above its decode phase, and the base
  difference on that route is about vector + pool - grey = 205,520,896,
  under AC1's 268,435,456 floor, so the floor was unattainable no matter
  how the prewarm was counted. The decode-only route removes the render
  phase from the measurement entirely, and the kernel high-water mark
  removes the 20 ms sampler's coverage question with it. A sampler kept
  beside the HWM would add nothing and reopen the gap question, so none is
  kept (round 3 S2).

## Dependencies, write ownership and resources

Backlog dependencies F-227 and F-216 are both done
(`docs/sprints/BACKLOG.md` lines 372 and 362, read this session), so nothing
orders this story behind pending work. Source-level order is `ocelli-pixel`
first, the viewer second, the harness third, documents last, matching the
approach.

**Write set.**

1. `crates/ocelli-pixel/src/auto_window.rs`, the counted core,
   `auto_window_frame` and `FrameRead`.
2. `crates/ocelli-pixel/src/stored_pixel.rs`, the strided reader and its
   fixture test.
3. `crates/ocelli-pixel/src/lib.rs`, one re-export line.
4. `crates/ocelli-pixel/tests/auto_window_frame.rs`, new.
5. `examples/folder-viewer/src/preview.rs`, `file_window_of`'s auto branch
   and its test module's direct `file_window_of` cases (S2).
6. `examples/folder-viewer/src/serve.rs`, test module only, refusal cases
   beside `grey_file_windowed` (line 6548).
7. `tools/bench/subjects.json`, one new row.
8. `tools/bench/src/runners/viewer_auto_window_peak.mjs`, new, with its
   parser, criteria checks and threshold arithmetic exported pure.
9. `tools/bench/tests/viewer_auto_window_peak_test.mjs`, new (round 4 S3).
10. `bin/ocelli.sh`, one appended entry in the bench arm's test list
    (lines 257 to 281) for the new test file (round 4 S3).
11. `tools/bench/src/viewer_work.mjs`, `serverRssBound` and its doc comment
    only.
12. `tools/bench/tests/viewer_work_test.mjs`, the bound test at lines 57 to
    64 (D4).
13. `docs/lld/cache.md`, the bound statement.
14. `docs/lld/benchmarks.md`, one sentence after the kept five-subject
    sentence at 693 to 695 naming `viewer.auto_window_peak`, and the
    `pet_no_window` term sentence (D4, round 5 S3).
15. `docs/lld/pixel-pipeline.md`, the automatic window section.
16. `README.md`, `examples/folder-viewer/src/use.html` and
    `examples/folder-viewer/src/more.html`, the user-facing sentences.

**Files this story does not write.** `examples/folder-viewer/tests/preview.rs`
is not written: AC9 keeps `the_route_labels_the_automatic_window_per_image`
green unmodified and every new route-level test lives in `serve.rs`'s test
module. `examples/folder-viewer/src/series_window.rs`, `held.rs` and every
other crate's source are untouched. `ci/bench-baseline.json` and the five
`tolerance_provenance` texts are untouched under answer (a) (S4).

**Sibling write ownership, from the six sibling plans (D3), read this
session.**

- `docs/lld/cache.md` is edited at completion by F-275 (its plan line 364),
  F-279 (its plan line 106) and F-248 (its write set item 11, the flight
  sentence at lines 301 to 304), beside this story. Four writers, different
  sentences, the no-concurrent-writer rule applies.
- `examples/folder-viewer/src/serve.rs` is written by F-202 (worker routes),
  F-241 and F-242 (video routes), F-248 (its dispatch arm,
  `histogram_route` and route-level tests, write set item 3), F-250 (one
  dispatch arm and one route function, write set item 4) and F-279
  conditionally, "only if a signature there must change" (its plan line
  776). F-275 declares no change to it (F-275 line 171). This story's
  `serve.rs` write is appended test cases only, staged with the preview
  hunk as one unit, and must not run concurrently with any of those.
- `examples/folder-viewer/src/preview.rs` is shared with F-280, the window
  owner story, and F-273, the reference scalar route. F-277's edit is one
  block, `file_window_of`'s auto branch at lines 1296 to 1315, plus its own
  test module. F-280 works the setters and F-273 the scalar route,
  different functions. The coordination rule is that F-277's preview hunk is
  staged as one unit and no other story edits `file_window_of` while it is
  open.
- `README.md`, `examples/folder-viewer/src/use.html` and
  `examples/folder-viewer/src/more.html` are shared with F-275 (one sentence
  each, F-275 line 167), F-248 (write set items 8 to 10), F-279 (its
  documentation edits) and F-250 (write set items 9 to 10). `more.html` is
  also named for F-249 by the round 2 ruling, whose own plan is an intake
  draft with no write-set section yet. F-278 names `README.md` and
  `use.html` as possible writes decided against F-273's landed tree, and
  never `more.html` (F-278 lines 1003 to 1023). Each story edits its own
  sentences and the file cannot have two writers at once.
- `docs/lld/benchmarks.md` is in F-273's write map, transcribed at F-278
  lines 970 and 1003, with F-278 landing on F-273's tree, and F-241 records
  its AC22 to AC25 there (F-241 line 364). This story's additions are beside
  those: two sentences. F-273, F-278, F-241 and F-277 cannot write it
  concurrently.
- `tools/bench/tests/viewer_work_test.mjs` is in F-273's write map,
  transcribed at F-278 line 970, with F-278 landing on F-273's tree. This
  story's addition is the bound test at lines 57 to 64. F-273, F-278 and
  F-277 cannot write it concurrently.
- `tools/bench/src/viewer_work.mjs` is this story's alone in S48: no
  sibling plan writes it, and F-202 and F-248 name it only as a read
  (F-202 line 2021, F-248 line 717). `tools/bench/subjects.json` is shared
  with F-241, whose AC23 registers a `viewer.video_playback` row in it
  (F-241 line 263), and F-250 records that it leaves the file unchanged
  (F-250 line 464). The two stories add different rows, and the
  no-concurrent-writer rule applies. F-278's comparison work lives in
  `comparison.mjs` and `comparison_run.mjs`, not these files, and F-278
  records no change to `bin/ocelli.sh` (F-278 lines 417 to 418).
- `bin/ocelli.sh` has four S48 writers on different arms (round 4 S3).
  This story appends one entry to the bench arm's test list (lines 257 to
  281). F-273 appends one entry to the same list for its
  `reference_loader_component_test.mjs` (F-273 line 280). F-202 registers
  its browser module under the viewer-browser arm (F-202 line 387) and
  F-248 writes that arm's list and description (F-248 write set item 7,
  lines 646 to 647). The two bench-arm appends and the two browser-arm
  edits each need the no-concurrent-writer rule, and the four entries are
  appended one per story, never rewritten wholesale.
- `crates/ocelli-pixel/src/auto_window.rs` and
  `crates/ocelli-pixel/src/stored_pixel.rs`, plus the one re-export line in
  `crates/ocelli-pixel/src/lib.rs`, are this story's alone in S48. Checked
  against every S48 plan this session: F-279 reads `stored_pixel.rs`'s
  unpack contract as the reason for its `ocelli-cache` shape tests (its plan
  lines 252 and 389) but writes none of it, F-275 quotes `auto_window.rs`
  lines 3 to 11 and writes no crate, and F-202 cites `auto_window.rs` 273
  and 537 to 550 as reads. No S48 row names the pixel crate's window or
  stored-sample files as writes.

**Flagged for the coordinator.** F-275's plan line 299 states that
`examples/folder-viewer/tests/preview.rs` is "written by F-277 and F-279 in
S48". F-277's plan writes none of it, as the non-goals above record. F-279
also only reads that file: its lines 597, 655, 831 and 870 cite
`tests/preview.rs` 8529, 8690 and 8752 as pinned receipts and behaviour
evidence, checked this session, and its plan names no write to it. What
F-275 actually needs is its own one new source-pin test in that file
(F-275 line 166), which is inside F-275's scope and outside F-277's. F-275
must own the sentence, and the coordinator should correct F-275's line 299
when ordering the stories. This plan does not order them.

**Resources.** No shader, no GPU resource in the change itself, no wasm
boundary, no ledger. The only exclusive resources in verification are the
GPU the oracle gate needs and the equipped host AC1, AC2 and AC10 measure
on, which run where the project's GPU and host live.

## Verification and evidence reuse

Focused checks, in this order.

```bash
bin/ocelli.sh check ocelli-pixel
bin/ocelli.sh test  ocelli-pixel
bin/ocelli.sh clippy ocelli-pixel
bin/ocelli.sh check ocelli-folder-viewer
bin/ocelli.sh test  ocelli-folder-viewer
bin/ocelli.sh clippy ocelli-folder-viewer
node --test tools/bench/tests/viewer_work_test.mjs
node --test tools/bench/tests/viewer_auto_window_peak_test.mjs
```

Selected by the diff, per the implement-feature table: `bin/ocelli.sh gate
docs` for the new doc comments, `bin/ocelli.sh gate prose` for the tracked
prose, `bin/ocelli.sh gate unsafe` for the touched Rust, `bin/ocelli.sh gate
bench` because subjects.json, one new runner, the harness module
`viewer_work.mjs`, two test files, `bin/ocelli.sh`'s
bench list and the bound test change, and
`bin/ocelli.sh gate oracle` because the diff touches pixel read arithmetic.
The oracle is confirmatory here, the rendered bytes are unchanged, and it
needs the GPU.

Final feature verification follows /verify --profile feature on the staged final integration tree. The sprint profile runs only after all stories complete or are carried.

Evidence identities and reuse.

- The instrument's figures are tied to the exact source of `file_window_of`'s
  auto branch, to the reservation at `auto_window.rs` line 226, and to the
  release binary identity the runner records, its path from
  `ensureViewerBinary` and its hash. A tree change to any of those
  invalidates them. The three RED differences from the base tree, the three
  GREEN differences from the changed tree, `s`, `sigma` and the mutant-run
  result are all retained in the
  completion record, with each case's parsed HWM line, the criteria and the
  runner's own exit statuses (round 4 D1).
- The equivalence set reuses `auto_window` over whole slices as the
  reference. Its expected values derive from the documented percentile rule
  and the documented stride rule, not from the new reader, per HLD 27.2 R2.
  The hand-computed window of AC3b derives from the same rules by arithmetic
  shown in the test's comment.
- AC10 reuses F-216's host class and record key,
  `darwin|27.0.0|arm64|Apple_M4_Max|16|51539607552`, from the F-227 AC17
  record in `docs/sprints/AS_BUILT.md` line 6095. A run on a busy host is
  recorded as an observation, never as the row passing, the rule F-227's own
  record states it met.
- The completion metadata stage follows the workflow: stage, gate, record,
  with `OCELLI_AGENT` set, so the receipt covers the tree that carries the
  instrument and the bound statement.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none added. The decode path loses its one
  frame-proportional allocation. The pool reservation is pre-sized at the
  cap at `auto_window.rs` line 226 and never grows
- unsafe: none. The round-1 counting allocator is withdrawn, so no
  `GlobalAlloc` is written and no dependency is added. The instrument is
  the kernel high-water mark of a fresh child process, read from
  `/usr/bin/time -l` at exit, and the workspace's pinned allocator is
  untouched (`mimalloc = "=0.1.52"`, workspace `Cargo.toml` line 169, read
  this session, building `libmimalloc-sys` 0.1.49's v3 sources, cited
  under `c_src/mimalloc/v3/` in the registry checkout per round 4 N1,
  `c_src/mimalloc/v3/src/arena.c` 977 to 988 and
  `c_src/mimalloc/v3/src/bitmap.h` 19 to 24)
- Tier A (WebGPU): full, unchanged bits (round 1 N11). The window is computed
  once on the CPU and tiers A and B take the same centre and width through
  `AutoWindow::transform` and `VoiParams::from_chain`
  (`examples/folder-viewer/src/more.html` line 481, read this session), with
  the GPU routes evaluating `ocelli-pixel`'s own bits since F-235
  (BACKLOG line 380). This story changes the memory shape of the CPU
  computation and no bits
- Tier B (WebGL2): full, unchanged bits, same reason
- Tier C (CPU): full, unchanged bits. The folder viewer renders on the CPU
  and the auto window runs there today. The change is the memory shape of
  that computation, and the bits are identical

All three rows are stated because an omission and a deliberate answer read
identically later. The feature does not gate on tier and no tier computes it
differently, so no row is unavailable.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | The strided reader's hand-computed stored values, 8, 16 and 32-bit containers, byte order, masking and sign extension, each citing PS3.3 C.7.6.3, and the length refusal before any read | `crates/ocelli-pixel/src/stored_pixel.rs` test module, the pattern of `every_container_width_and_byte_order_reaches_the_same_stored_value` and `wrong_lengths_are_refused_before_output_mutation` |
| unit | The cap invariant at the boundary sizes, the FrameRead refusals, the pool reservation never growing, and `file_window_of` directly with a short slice and an `Err` padding (S2) | `crates/ocelli-pixel/src/auto_window.rs` test module, the new `crates/ocelli-pixel/tests/auto_window_frame.rs`, and `examples/folder-viewer/src/preview.rs`'s test module |
| property | The frame route and the whole-slice route agree bit for bit over the size, container and basis set, f32 fields by `to_bits`, plus the hand-computed window over the cap | `crates/ocelli-pixel/tests/auto_window_frame.rs`, a new file so `tests/auto_window.rs` stays byte-identical |
| measurement | The kernel HWM difference at the largest admitted frame, one fresh process per case, three paired runs per tree, RED before and GREEN after, with the windowed control, the equal-length no-window file, the completed D4 criteria, `s` and `sigma` and the runner's exit statuses | `tools/bench/src/runners/viewer_auto_window_peak.mjs` |
| unit | The runner's pure parser and criteria checks over a captured stderr sample carrying both the `maximum resident set size` and the `peak memory footprint` lines and a viewer log line, each failing criterion red, and the threshold and mutant arithmetic `2 * s + 2 * sigma < 67,108,864` and every `D_changed,i <= 4,194,304 + s + sigma`, with hand-computed cases for a base run below the prediction taken in absolute value, the changed tree carrying the larger spread, one base run under 268,435,456 failing the floor while others pass, and a base difference at or above 339,738,624 invalid (round 5 D1), a base-only case where `2 * s + 2 * (base spread)` reaches 67,108,864 and returns to the coordinator, and a case whose base spread passes the early check but whose changed-tree spread fails the step 7 re-check, which reports no AC2 verdict (round 5 S1), the criteria checks taking a recorded case object with statuses, headers, pgrep output and sysctl readings as well as the stderr sample (round 5 N5) | `tools/bench/tests/viewer_auto_window_peak_test.mjs`, registered in `bin/ocelli.sh`'s bench list on the `viewer_colour_frame_test.mjs` precedent |
| contract | The bound formula the story writes, asserted at the named radiograph figures | `tools/bench/tests/viewer_work_test.mjs` lines 57 to 64 |
| browser | The per-image label and drawn bytes unchanged | `examples/folder-viewer/tests/browser/auto.mjs` green unmodified |
| golden | No new golden row. The drawn bytes are unchanged, AC9, and `bin/ocelli.sh gate oracle` re-runs the corpus comparison as the focused check | `tools/oracle/` |
| external | The resident bound re-reported on the equipped host | `tools/bench/src/runners/viewer_resident_memory.mjs` |

The fixture is mandatory and first, HLD 27.2 R3. Its expected values come
from the PS3.3 C.7.6.3 rule, worked by hand in the comment, never from the
reader.

## Parity surface covered

None. `docs/hld/B-parity-surface.md` names no row this story can establish.
The nearest surface, the three VOI LUT functions, was F-227's and is
unchanged. The floor note is recorded in the normative section: cornerstone
5.8.2's own no-window fallback scans every decoded pixel for a minimum and a
maximum with no allocation beyond the decoded array, and takes the window
from those two numbers, and Ocelli's percentile window is the declared
measured divergence, kept here at the pool's own memory cost.

## Deviations

None. The bound change rides the mechanism F-227's own approval set: a named
term in `docs/lld/cache.md` with the fixed constant adjusted, recorded by the
completion step, not a `D-NN` row. No row is proposed for
`docs/hld/DEVIATIONS.md`, and no existing deviation is relied on beyond
D-07's honesty rule for the tier rows.

## LLD impact

- `docs/lld/cache.md`: the bound statement gains the per-image auto window
  pool as part of the named auto window term, at most `2 * P` pools of
  4 MiB, and the fixed constant per the operator's answer.
- `docs/lld/pixel-pipeline.md`: "The automatic window" (line 217, read this
  session) gains the frame route, its stride read straight from the decoded
  bytes, and the sentence that the per-image window materialises nothing
  proportional to the frame.
- `docs/lld/benchmarks.md`: lines 693 to 695 stay as F-216's own
  five-subject record and one sentence after them names
  `viewer.auto_window_peak`, and the `pet_no_window` paragraph at
  lines 735 to 740 states the widened term and the constant per the
  operator's answer (D4, round 5 S3).

`docs/lld/series-open.md` and `frame-open.md` are unchanged, the routes they
describe keep their behaviour.

## User-facing documentation impact

- `README.md`, the memory paragraph at line 329 (verified this session): one
  sentence naming the per-image automatic window's own reservation, at most
  4 MiB, beside the series window sentence that is already there.
- `examples/folder-viewer/src/use.html`, the Use book's memory paragraph at
  line 276 (verified this session): the same sentence.
- `examples/folder-viewer/src/more.html`, the automatic window section
  (round 1 S6): the lives-in sentence at line 470 and the Library API
  details block at lines 471 to 479 list every public auto window entry
  point, `AutoWindowPool`, `auto_window` and `series_sample` today, and gain
  `auto_window_frame` and the `FrameRead` refusal. The comparison table row
  at line 188 and the policy paragraph at line 480 describe which window is
  drawn and how it compares to cornerstone, and the tiers paragraph at line
  481 names the tier routes, none of which this story changes.

## Original consolidated questions, now answered

**The fixed constant and the kept total.** The frame route's residual is one
4 MiB pool per concurrent auto window computation, at most `P` per-image
decodes and at most `P` series rounds, so the named term widens from
`P * 4 MiB` to `2 * P * 4 MiB`, 16 MiB at `P = 2`, 8 MiB more than today.
The bound's total is the operator's answered budget, 528,194,192 bytes, kept
on 2026-11-07 per `docs/lld/cache.md` lines 203 to 204 (N6).

- Options.
  - (a) Drop the fixed constant from 24 MiB to 16 MiB and keep the total at
    528,194,192, the move F-227 made when its pool term landed. The
    implementer re-derives the constant's need first, from the release
    binary size, the worker and connection thread stacks, and the measured
    allocator slack, and reports it before the LLD edit is recorded. Under
    (a) `ci/bench-baseline.json`, the five `tolerance_provenance` texts and
    `held.rs` 476 to 477 are unchanged, because the total they name is kept
    (S4), and the `viewer_work_test.mjs` figure stays 259,758,560 because
    the widened term and the dropped constant cancel.
  - (b) Keep the constant at 24 MiB and raise the total to 536,582,800,
    the kept total plus the 8 MiB the widened term adds. Under (b) the
    story also writes `ci/bench-baseline.json` line 718's
    `rss_bound_bytes`, the five `tolerance_provenance` texts that name the
    528,194,192 bound (lines 422, 471, 534, 585 and 648, all read this
    session), `held.rs` lines 476 to 477's comment, and the
    `viewer_work_test.mjs` assertion, 259,758,560 to 268,147,168 (D4,
    S4), and `held.rs` joins the write set for those two lines only.
  - (c) Price the per-image pool inside the existing `P * 4 MiB` by arguing
    series rounds and per-image decodes cannot overlap. Rejected by this
    plan: `WORKERS` is 2 (schedule.rs const at line 24, its doc naming it
    `P` at line 23), a round's load is not pinned to its home worker, and
    `HOME_WAIT` is how long a decode waits for its home worker before any
    worker takes the job (schedule.rs lines 28 to 32, the predicate in
    `acquire_decode_within`), so a series round and a per-image decode hold
    the two slots at once and the peak bound must cover both pools.
  - (d) Lend the permit's counted `Workspace.scratch` to the per-image pool
    during `decode_held` (round 1 S4), the HLD 20 caller-provided-buffers
    shape. The frame would be unpacked into the permit's own scratch
    exactly as `series_window::fold` does (`series_window.rs` lines 334 to
    372, read this session), charged by `workspace_bytes` (`held.rs` lines
    462 to 470), instead of read strided from the source. Cost, corrected
    per the round 2 S3 ruling: every grey preview already grows the permit
    scratch to the full frame through `grey_from_samples`' resize at
    `preview.rs` 1545 to 1546, for any frame whose stored width the table
    does not cover, so (d) adds growth only on the decode-only routes,
    which are the `/value` route (`value.rs` 257), the two `/measure`
    routes (`measure.rs` 269 and 395) and the series round's decode
    (`serve.rs` 1952). `decode_held` (preview.rs line 804) takes `native`
    and `samples` buffers today and would need the scratch too, threaded
    through its call sites. Grepped this session: 15 `decode_held(`
    matches in the crate, 10 of them production call sites across
    `serve.rs` (6), `value.rs` (1), `preview.rs` (1) and `measure.rs` (2),
    and 5 in test modules, plus a borrowed-buffer pool API so the round
    and the decode borrow without aliasing. Weighed against (a) and (b):
    (d) does **not** avoid changing the operator's budget. The per-image
    pool of one is still a new 4 MiB reservation, so the term still widens
    and (a) or (b) still applies, only the pool's placement moves into the
    permit term. And the workspace keeps its capacity for the permit's
    life (`held.rs` lines 408 to 409), so a decode-only route serving one
    8192 x 8192 no-window frame would grow that permit's counted scratch
    by 256 MiB, where the strided route materialises nothing at all.
    Rejected by this plan, recorded because the lead asked.
- Recommendation: (a), with the re-derivation as a gate on recording. The
  precedent is F-227's own ruling and the constant has absorbed a term
  before.
- Affected ACs: AC8 and AC10, which cannot be written or reported without
  the answer, and the harness files and baseline records D4 and S4 name,
  whose touched set differs between (a) and (b).
- Deferral cost: AC8 blocks, and with it the completion, since the bound
  statement is the story's counted half. The code half is independent and
  could land first, but the story would sit carried.
- Decision owner: the operator, because the total is the operator's answered
  budget. The draft proceeds on (a) as the working answer, marked as such in
  AC8, and the completion step records the operator's answer whatever it
  is.

## Open questions

None. The2026-11-14 Operator decision section records the selected option.
Historical alternatives above remain for rationale. Conditional proofs and
implementation observations retain their stated acceptance owners and are
not passed by the operator answer.

## Appendix, measurement-sequence amendment, UNAPPROVED, 2026-11-16

Status. Proposed by the GLM worker after a bounded functional HTTP
diagnostic. This appendix changes no approved criterion, threshold, formula,
budget or tolerance. It awaits independent root approval before any runner,
test or registration edit. The approved plan text above is unchanged and its
byte identity is preserved.

Observation. One synthetic control per case, 8 by 8 MONOCHROME2 16-bit
Explicit VR Little Endian Part 10, windowed control and no-window, against
the pinned release viewer at SHA-256 e442ce36f27db52b949b8e7986df4cca2b9283
86cf6c92f3a51da785e56a0c, started directly with no time wrapper, no RSS or
HWM collector and no benchmark harness. Evidence:
/private/tmp/S48-F277-glm-func-diagnostic/functional-diagnostic-evidence.json.
The observed route behaviour is identical for both cases:

| Step | Route | Observed |
|------|-------|----------|
| 1 | GET /held | 200, files 0, frames 0, used 0, inflight 0, kept 0, budget 536870912, build release |
| 2 | POST /file | 200, X-Ocelli-Held 1, id assigned, the reply body is the inspect JSON itself |
| 3 | POST /inspect by id, encoded bytes still held | 200, windowCenter 40 and windowWidth 400 for the control, both empty for the no-window case |
| 4 | GET /held | files 1, frames 0, kept 0 |
| 5 | POST /value | 200, X-Ocelli-Source decoded |
| 6 | GET /held | files 0, frames 1, kept 0 |
| 7 | POST /inspect by id | 410, X-Ocelli-Error file-gone |

Diagnosis. Step 6 to 7 is the confirmed cause, matching the source: when the
single frame completes, `take_encoded_if_ready` (held.rs 2207, called from
`store_frame_with` at held.rs 1411) sees every frame of the file held and
removes the encoded bytes, so the file count drops to 0 while the frame count
rises to 1. A classic single-frame file keeps no kept inspect reply (kept
stays 0 in every census, kept replies exist only for a per-frame functional
group multiframe per the cache LLD), so `inspect_route` (serve.rs 2190 to
2197) finds neither a kept reply nor the file bytes and answers 410. The
runner's current case order, /file then /value then /inspect, therefore can
never satisfy its own AC1 inspect criterion on any classic single-frame file.
No production retention change is proposed or made.

Proposed amended case order, runner-side only.

1. GET /held before the /file post, asserting files 0, frames 0, used 0,
   inflight 0 and the budget, exactly as approved.
2. POST /file, asserting 200 and X-Ocelli-Held 1, exactly as approved.
3. POST /inspect by id while the encoded bytes are still held, asserting 200
   and the case's own window fields. This replaces the current post-value
   inspect as the window-fields observation.
4. POST /value, asserting 200 and X-Ocelli-Source decoded, exactly as
   approved. The decode still runs through decode_for_value, so the measured
   transient is the same decode the plan names.
5. GET /held after the value, asserting the budget as approved and adding the
   now-understood census signature: files 0 and frames 1, the recorded
   evidence that the encoded bytes were removed by the completed decode.
6. Optionally, POST /inspect by id once more, recorded as an expected 410
   file-gone confirmation rather than a failure, so the removal itself stays
   observed. Root may drop this step without affecting the rest.

Why the amendment preserves the plan's substance.

- Windows. The window fields still come from the same inspect JSON of the
  posted file's parsed data set. Step 3 observes them at a point where the
  encoded bytes are still held, and the diagnostic confirmed the reply is
  200 with the correct fields there, empty for the no-window case and 40 and
  400 for the control, exactly what AC1 asserts.
- Actual decode. Step 4 is unchanged and still the single POST /value
  through decode_for_value, so the high-water-mark difference remains the
  decode-only transient the plan measures, including the auto-window branch
  on the no-window case. Nothing about the decode route moves.
- Current memory model. No retention change: take_encoded_if_ready keeps
  dropping the encoded bytes exactly as the production code does today, kept
  stays 0, and the /held budget assertions are unchanged. The instrument
  adapts to the product, never the reverse.
- All fixed numerical criteria. The prediction 272629760, the floor
  268435456, the pool 4194304, the upper invalid bound 339738624, the named
  mutant residual 67108864, the s and sigma arithmetic and every other fixed
  figure are untouched. The amendment changes only the order of two HTTP
  posts inside each case and records one more census line.

Scope. If approved, the edit touches the runner's case sequence and its
pure criteria function and test file, and nothing else. The product, the
registration and the subjects row are unchanged. Until approval the frozen
instrument tree stays exactly as staged, tree 603fae2e31cc5bf43944e982519ad
89aeb8905ba, and no acquisition is authorised by this appendix.

## Appendix annotation, root approval, 2026-11-16

Root's independent review
(.claude/reviews/F-277-measurement-sequence-design-codex-pass-1.md, canonical
checkout) approves the bounded measurement-sequence amendment above against
the plan body at SHA-256 eeccd2dda88c495194491d5e28793ba8e5d7ef3dd9b02389968
6195759f64363. Steps 1 to 5 are approved for the measured acquisition.
Optional step 6, the expected-410 confirmation inspect, is OMITTED from
measured acquisition because the independent functional diagnosis already
records the post-value 410. The amended case order is: /held, /file, /inspect
by id while held, /value, /held with the census signature files 0 and frames
1 checked from the observed record. This annotation appends to, and does not
alter, the approved prefix or the amendment body above.

## Carried to S49, 2026-11-23

The operator closed S48 with the ready set and carried F-277. No F-277 code
is in the S48 tree. The product prototype under /private/tmp no longer exists
and its code restarts from the plan, while the amended benchmark instrument
reviewed clean in instrument pass 5 is kept on branch work/f-277-instrument
for S49 to resume, and the plan carries the approved measurement-sequence
amendment. Its baseline measurement was deferred by the operator with every
performance and memory acquisition.

## Operator ruling on measurement order, 2026-11-23

In the S49 design round the operator ruled that every release measurement
runs in one batch on an idle F-216-class host near the end of the sprint.
F-277's product code restarts from this plan before that batch, and the
instrument on `work/f-277-instrument` is integrated with it. The baseline is
taken in the batch from a worktree at the S49 base commit `410a747f`, which
holds no F-277 product code, with the instrument applied, using the case
order of the approved measurement-sequence amendment. Nothing else in this
plan changes: no criterion, threshold, budget or tolerance.

## Coordinator correction, the remote route's automatic window, 2026-11-24

The Scope item that says no automatic window exists in the wasm session was
true at design time and is not since S48: `crates/ocelli-wasm/src/remote.rs`
computes a per-image automatic window for the remote route over the frame
it has already unpacked into `stored_scratch`, with the same 2^20 pool. That
scratch is the remote decode's own buffer, in the browser decode worker,
outside the folder viewer's resident bound, so this story's bound neither
applies to it nor changes it. Product pass 2 measured that routing it
through the frame provider unpacked the frame's samples twice for bit-identical output,
so the remote route keeps `auto_window` over its scratch, and the test in
`crates/ocelli-wasm/tests/remote_independent.rs` pins its window.
