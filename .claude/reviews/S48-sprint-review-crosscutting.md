# S48 whole-sprint review, cross-cutting part

Reviewer C of three. Scope: repository rules, ledger integrity, deviations,
build and size records, and this session's OpenJPH toolchain change. Nothing
was staged, committed or edited. This file is the only write.

## The tree under review

- Worktree `/private/tmp/ocelli-s48-integration`, `git write-tree` =
  `a72a12616877529149443cc75fd679dcb558fb9a`, matching the brief.
- **The worktree HEAD is not 6134e92e.** HEAD is `c1dd2731` ("integration:
  composition plus F-242, conflicts marked"), on a synthetic parentless chain
  `6206ccbc` then `8f7610c4`. `git diff --cached HEAD` is therefore only the
  37-file conflict resolution. The whole-sprint diff reviewed here is
  `git diff 6134e92e a72a1261`: 327 files outside `.claude/`, about 177k
  insertions. No conflict marker remains in the index.

## Gates run in the worktree

| Gate | Result |
|---|---|
| prose | green, 1644 files |
| content | green, `--tracked` |
| backlog | green, 310 F-IDs, 197 done |
| deviations | green, 35 declared |
| provenance | green |
| unsafe | green |
| pins | green, wasm-bindgen and wgpu exact |
| bindgen | green |
| `guard_census.py` | OK, 1741 refusals all claimed, 0 watched by nothing |
| probes of decode-graph, pins, corpus, video-synth, video-corpus-audit (`guard_probe.py --profile deep`, 100 probes) | 99 red for their reason, 1 accept green, 26 controls green |
| `deviation_check.py` | OK, 35 deviations, every citation resolves |

## Findings

### Defects

**D1. CI `video-browser` never builds the MPEG-2 module that its library suite serves.**
`.github/workflows/ci.yml:476-479` builds only `bin/ocelli.sh wasm-video`
before `npm run test:video:library`. `packages/core/browser/video.mjs:258`
and `:2435-2441` serve `/mpeg2/` from `crates/ocelli-wasm/pkg-mpeg2`, and the
F-242 S2 control at `:3112` and `:3219` loads `/mpeg2/ocelli_wasm.js`
unconditionally. On a fresh runner that read fails, the server answers 500,
and the control goes red. `gate wasm` builds all four modules
(`bin/ocelli.sh:447-451`), but it runs in a different job. No gate in
`gate --sprint` runs these browser suites, so the 37-of-37 result does not
cover this.

**D2. The folder viewer's browser video suite still requires MPEG-2 to be refused as "F-242".**
`examples/folder-viewer/tests/browser/video.mjs:20` lists `video_mpeg2_es`
and `video_mpeg2_ts`. `:234` requires an unpainted MPEG-2 case's notice to
match `/MPEG-2.*F-242/`, and `:244` asserts `codec !== "mpeg2"` on the
painted path. F-242 now decodes MPEG-2 natively in the folder viewer
(`examples/folder-viewer/src/video_source.rs:12-14`, and
`page.html:1904-1909` names refusals as "The MPEG-2 decoder refused ..."
with no "F-242"). Both outcomes therefore fail. README.md:323-325 and
more.html:184 say a local MPEG-2 file plays, so either the suite or the
claim is wrong. `:585` also drops MPEG-2 from `frameCoverageComplete`, so
F-242's folder-viewer playback has no browser frame-identity evidence.
Only the CI job from D1 runs this suite.

**D3. `ci/wasm-decode-size.json`'s note states a delta that its own figures contradict.**
`ci/wasm-decode-size.json:4` says the module is "206411 bytes above F-202's
record of 2204235". 2410896 - 2204235 = 206661. The run-state ruling
records the measurement as 2410927, which gives 206692. Neither number is
206411. The raw bytes (2410896) and gzip -9 (1032615) do match the built
`pkg-decode` exactly. The record was also hand-written, not produced by an
accept path. `scripts/pin_and_size_check.py` has no `--accept-decode-size`
and no gzip ceiling, both of which F-202's AC11 and F-249's AC14 require. It
drops F-110's history instead of keeping the render record's `rebaselined`
chain, so the 16455 to 2204235 step (F-202, more than 2.1 MB) is recorded
nowhere in any committed record.

**D4. A deviation row is missing for a module that both decodes and renders (see the verdict below).**

**D5. `docs/lld/build-targets.md` still describes the four modules as they were before the measurement.**
- `:999-1002` says the mpeg2 record "is the unmeasured placeholder until
  the first real build records its measurement". It now records 3177941.
- `:999` says the plain video build "keeps pkg-video's recorded bytes".
  The built `pkg-video` measures 3,087,206 bytes against the record's
  2,943,774. That is 143,432 bytes of growth that no record or LLD
  attributes, and it leaves 3,756 bytes of headroom under the 3,090,962
  ceiling.
- The decode module's two re-baselines (2204235 and 2410896) and its new
  edges to `ocelli-dicom`, `ocelli-codec` and the image codecs appear only
  as "F-202's decode-worker edges" in the F-242 AC12 paragraph (`:520`). The
  decode section (`:71-77`, `:548-555`) still cites 16,455.
- `:82` says the remap reaches "the three current wasm-pack callers". The
  callers are now five, because `wasm-video` (`bin/ocelli.sh:851`) and
  `wasm-mpeg2` (`:877`) call `wasm_remap_config` too.
- The header (`:3-4`) is dated 2026-11-20 and its contributor list lacks
  F-202, F-241, F-242 and F-249, which all wrote sections or records here.

**D6. The whole-sprint review is running before the workflow allows one.**
`.claude/WORKFLOW.md:40-45`: "Steps 4 and 5 run once, after every story is
completed or carried. ... Do not run the sprint profile, `gate --sprint` or a
whole-sprint review while any story is still open." `sprint_workflow.py
status` reports 16 stories not complete: 9 integrated, 5 in-progress, 2
pending. The run state's `S48-gate-sprint` records "37 of 37 green" after a
run that had 4 failures (packages, guards, guards-deep, oracle), which were
fixed and re-run. WORKFLOW `:117-118` says to record sprint failures as
failures, not as successes with a prose caveat. `.claude/verify-ledger.json`
holds no receipt for `a72a1261`, and `sprint_reviews` in the run state is
empty. `close-preflight` will not accept this evidence.

**D7. F-250's implementation is in the tree, but its run state is `pending` and no implementation review is in the canonical index.**
`examples/folder-viewer/src/compare.rs` (2026 lines, "The F-250 metadata
comparison") and `tests/browser/compare.mjs` ("F-250 ... AC2 to AC9") are
integrated. `.claude/reviews/` holds only F-250's five design passes. The run
state's log names implementation passes ("F-250-s1 pass 2 D0 S2 N2",
"F-250-s2-route pass 4 D0 S1"), but their reports live in session scratch
(`f250-*`). F-249 is in the same position: its run state is `pending`, yet
its slices are integrated and its operator decode re-baseline has been
applied.

### Smells

**S1. D-34 and D-35 still read "Planned, F-202 is not yet built"** (`docs/hld/DEVIATIONS.md:51-52`).
F-202's stage-once decode protocol and the decode-worker edges are in the
tree, and `scripts/decode_graph_check.py` enforces the D-35 allowlist.

**S2. `ci/wasm-mpeg2-size.json` is a minimal record.**
- `:4` says "Re-baselined with --accept-mpeg2", which is the generic text
  `accept_mpeg2_budget` writes (`scripts/pin_and_size_check.py:949-951`).
  This is a first measurement, not a re-baseline.
- It carries no measurement date, source tree, artefact sha256 or
  `ceiling_bytes`, which the video record does carry.
- It does not record that the first byte count was taken by operator
  decision.
- It does not say that the module (3,177,941) is larger than the video
  ceiling it was split out to protect, and larger than the 7d combined probe
  (3,155,038, plus 22,903).
- The bytes do match the built `pkg-mpeg2`.

**S3. The census budget moves for decode-graph and pins are not declared in their entries.**
corpus (49 to 51), video-synth (22 to 46) and video-corpus-audit (33 to 34)
each name their new refusals and the standing tests that drive them, and I
confirmed that every named test exists. decode-graph (27 to 40 over the
sprint, 38 or 39 to 40 in the resolution) and pins (88 to 103) are equal to
the census and their probes all pass. Their catalogue entries
(`scripts/guards/catalogue.py`, ids `decode-graph` and `pins`) still do not
say which new sites are probed and which ride the `"*"` claim, as
`guard_census.py --record` asks. `decode-graph`'s `spec` cites F-110 and
F-202 only, not F-241 or F-242. In the resolution, F-242's
`decode-graph.decode-worker-dicom-crate` probe was dropped in favour of the
composition's `decode-worker-unpinned-crate`, which is acceptable, but no
note records it.

**S4. The F-281 publication scan requires only `pkg` and `pkg-decode`** (`scripts/pin_and_size_check.py:694`).
`pkg-video` and `pkg-mpeg2` are scanned only when they happen to be present
(the `pkg*` glob at `:690`). Both are shipped modules.

**S5. The OpenJPH change is recorded nowhere a reader would look.**
The re-recorded digests are correct (see the toolchain section). Even so,
`docs/lld/corpus.md:69-81` frames the OpenJPH drift as "someone's
deliberate decision to make", and that decision has now been made with no
LLD or AS_BUILT note. The canonical checkout's `corpus/data` was regenerated
in place (files dated 2026-11-22 21:32), so the canonical working tree at
`6134e92e` no longer matches its own `corpus/manifest.tsv` until this tree
lands.

**S6. CURRENT_SPRINT.md is stale against the tree** (`docs/sprints/CURRENT_SPRINT.md`).
- `:116` says "No feature integration or completion is claimed".
- `:80-82` counts 133 + 8 = 141 manifest rows. The manifest holds 145,
  because F-242 added 4.
- F-242's lazy module, decoder and integration are not mentioned in the
  narrative.
- F-246 is `carried` in run state but `pending` here, and it has no reason
  under `## Carried forward from S48`, which close-preflight requires
  (WORKFLOW `:60-63`).

**S7. CLAUDE.md is stale on the registry.**
`CLAUDE.md:186` ("all nineteen transfer syntaxes the codec registry knows")
and `:199` ("Seventeen of the nineteen known") disagree with
`crates/ocelli-codec/tests/registry.rs:568`, `KNOWN_SYNTAX_COUNT = 35`, and
with more.html:574. Flagged for the operator, not for an agent edit.

**S8. Two pixel-arithmetic fixtures cite no DICOM clause.**
- `crates/ocelli-geom/tests/livewire.rs` cites the F-077 plan and a
  cornerstone `LivewireScissors.js` transcription.
- `crates/ocelli-geom/tests/measure.rs` cites plans only.

Livewire derives its costs from pixel gradients, so it is pixel-arithmetic
adjacent. No PS3.3 clause governs it, and the oracle-derived citation fits
the rule's "or the oracle" reading. It is recorded as a smell rather than a
defect.

### Nits

- **N1. Missing spaces in CURRENT_SPRINT.md**, which the prose gate does not
  catch:
  - `:61` "S49,5w and3w", "is39w"
  - `:80-115` "all133", "all141", "entries,46", "recorded63a4 tree:133",
    "written,74", "passes,59", "and0", "passes92", "count1", "and438",
    "with432", "and6", "candidate56769be3", "Chrome92", "worker227",
    "raster26", "page1132", "passes74", "with59"

  Also `docs/lld/build-targets.md:172` "fixed8-byte".
- **N2. `.github/workflows/ci.yml:263`** says "eight video codec/container
  cases". `VIDEO_CASES` holds 12.
- **N3. The S48 table in `docs/sprints/SPRINT_PLAN.md:779-784`** has its
  `|---|` separator after the F-273 row instead of directly under the
  header. This predates the sprint.
- **N4. F-282's tracker title** ("Dirty layers recompose on a shared render
  target", `SPRINT_TRACKER.md:238`) differs from its BACKLOG title. This
  predates the sprint.
- **N5. `ci/wasm-mpeg2-size.json:5`** uses thousands separators
  ("3,155,038"). No other record does.

## Hard rules, item by item

- **Patient data.** None found. `identity_mpeg2.mp4` is a 1946-byte
  ffmpeg-built synthetic clip: 64 by 64, 12 frames, generated by
  `generate_identity.py` from a fixed I420 code pattern. Its sha256 and the
  generator's sha256 both match `identity_gold.json`. All the identity
  fixtures and the 24 new crafted MP4, H.264 and H.265 fixtures are
  synthetic. `__pycache__` is ignored. All 12 new video corpus rows are
  `Ocelli synthetic, scripts/corpus_synth.py`. `gate content --tracked` is
  green.
- **dwv, Horos and Grok.** No added line names them except
  `SOURCE-POLICY.md` and the catalogue's limit text about the guard. The
  provenance gate is green. The ISO 13818-4 conformance streams are
  correctly kept out by the new SOURCE-POLICY section, and the rule that
  libmpeg2 and FFmpeg's decoder source are out of bounds, never read or
  depended on, is now enforced.
- **`unsafe`.** None added. The matches are comments and CSP
  `'wasm-unsafe-eval'` strings only.
- **wgpu.** `=30.0.1` is unchanged. The only new crate edges are `sha2`
  (already a workspace dependency) and `ocelli-geom` into `ocelli-wasm`.
- **Prose.** No em-dash was added. The prose gate is green, with the
  spacing nits above.
- **Pixel-arithmetic fixtures:**

| New pixel-arithmetic function | Fixture and citation |
|---|---|
| `mpeg2::idct::idct` | `tests/mpeg2_idct.rs`, H.262 7.5 and Annex A, reference double sum, hand rows |
| `mpeg2::quant::{intra_dc_mult, quantiser_scale, inverse_quantise}` | `tests/mpeg2_quant.rs`, H.262 7.4.1 to 7.4.5, Tables 7-4 and 7-6, hand-worked, plus unit tests citing 6.3.11 and Table 7-6 |
| `mpeg2::motion::{predict_block, reconstruct_vector, dual_prime_*, chroma_vector, combine_predictions, add_residual, round_half_away, div_floor_2}` | `tests/mpeg2_motion.rs`, H.262 7.6 and 7.6.4, exact rational golds shown per assertion |
| `mpeg2::picture` reconstruction (`place_*`, `saturating_sample`, matrices) | `tests/mpeg2_picture.rs`, 60 clause citations, plus Table 7-9 and 7-10 unit tests |
| `mpeg2::output::{visible_i420, visible_luma}` | `tests/mpeg2_output.rs`, H.262 6.3.3 and 6.1.1.8, hand-worked bytes |
| `mpeg2::colour::stream_colour` | `tests/mpeg2_colour.rs`, H.262 and PS3.3 |
| `ocelli-pixel` `map_video_planes`, `ybr_to_rgb`, `with_video_colour`, `video_plane_layout` | `tests/color.rs` (PS3.3 C.7.6.3.1.2, BT.601 and BT.709 by H.273 code point), `tests/video_planes.rs` |
| `icc::cie_lab_to_linear_srgb`, `encode_srgb` (made public) | `ocelli-render/tests/mask.rs` AC8, PS3.3 C.10.7.1.1, hand chain to 119, 119, 119 |
| `ocelli-pixel::mask` display resolution | `tests/mask.rs`, PS3.3 |
| `ocelli-render` `raster_converted_rgb_into`, `converted_colour_window`, mask substitution, `mask_display_bytes` | `tests/cpu.rs`, `tests/converted_rgb.rs` (PS3.3 C.11.2), `tests/mask.rs` |
| `ocelli-dicom` `presentation_mask`, `overlay_bits`, `shutter_bits`, `presentation_color` | `tests/overlay.rs`, PS3.3 |
| `frame_presentation::{frame_rescale, frame_window_slots, frame_voi_function}` | `tests/frame_presentation.rs`, 15 PS3.3 citations |
| `display_aspect::frame_display_aspect` | `tests/display_aspect.rs`, PS3.3 10.7.1.3 and C.7.6.16 |
| `geom::roi_statistics` (now generic) | `tests/stats.rs`, hand oracle, arithmetic stated unchanged |
| `geom::livewire_*`, `measure::closed_spline_ring` | hand-computed, plan and cornerstone citations only (S8) |
| `ocelli-wasm` video and query paths | delegate to `ocelli-pixel` and `ocelli-geom`, with no new arithmetic copy found |

No missing fixture rises to a defect.

## Deviation verdict

**A deviation row is needed, and D4 above is that finding.** The HLD states no
module count, lazy loading or code splitting, so a fourth lazily loaded
module is not by itself a departure. It does state the worker roles:

- `docs/hld/21-worker-protocol.md:29`: "Three roles: the main thread, N
  decode workers each with its own WebAssembly instance, and one render
  worker owning the GPUDevice and every OffscreenCanvas." It goes on, in
  paraphrase, to say that decode workers never touch the GPU and the render
  worker never decodes.
- `docs/hld/07-concurrency-and-typescript.md:20` says the same.

`mpeg2-worker = ["video-worker"]` and `video-worker = ["render-worker", ...]`
(`crates/ocelli-wasm/Cargo.toml`). So `pkg-mpeg2` links wgpu, the session,
the canvas and the renderer, and `packages/core/src/video.worker.ts:5`,
`:125` and `:195` hands that worker an OffscreenCanvas and binds it.

That worker therefore renders, owns an OffscreenCanvas outside the one render
worker, and decodes MPEG-2 in Rust. D-32 covers only WebCodecs output, and
explicitly says "MPEG-2 is decoded in Rust by F-242 and does not take this
route". D-35 covers the decode module's dependency set, not the role split.
F-242's plan says "None" under Deviations (`.claude/plans/F-242-design.md:251-253`)
because it only tested D-32.

The same gap exists for F-241's third module, which this sprint also
introduces. One new row, or a D-32 amendment, should record that the video
and MPEG-2 modules are render-capable workers that also decode, cite §21 and
§7, and point at the operator rulings of 2026-11-12 (third module) and
2026-11-22 (fourth module). `deviation_check.py` is green only because no
plan names a deviation for this.

## Size and build records

| Record | Recorded | Built in worktree | Ceiling | Consistent? |
|---|---|---|---|---|
| `wasm-size-budget.json` (render) | 2,207,285 | 2,216,647 (+9,362) | 2,317,649 | yes, unchanged this sprint, note true |
| `wasm-decode-size.json` | 2,410,896 | 2,410,896, gzip 1,032,615 | 2,531,440 | bytes yes, note delta false (D3), no history or accept path |
| `wasm-video-size.json` | 2,943,774 | 3,087,206 (+143,432) | 3,090,962 (explicit, equal to 1.05 x bytes) | inside ceiling, growth unattributed, 3,756 bytes headroom (D5) |
| `wasm-mpeg2-size.json` | 3,177,941 | 3,177,941 | 3,336,838 (derived) | bytes yes, note minimal (S2) |

The build provenance of the four artefacts (`pkg` and `pkg-decode` at 22:57,
`pkg-video` and `pkg-mpeg2` at 22:30) against tree `a72a1261` is not
recorded.

## The toolchain change

- **Only the intended rows moved.** Over the sprint, `corpus/manifest.tsv`
  changed exactly the 8 HTJ2K rows' `sha256` and added 12 video rows: 8 from
  F-241, and 4 from F-242 (`video_mpeg2_es_interlaced`, `_es_fields`, `_ps`,
  `_es_mono2`). Those 8 are every `.201`, `.202` and `.203` row in the
  manifest. `corpus/decode-digests.tsv` changed only those 8 rows'
  `file_sha256`, and every `decode_sha256` is unchanged.
- **Digests match.** All 145 manifest digests and all 46 decode-digest
  `file_sha256` values match `corpus/data` (the symlink to canonical), and
  the two TSVs agree with each other.
- **Why only the file digests moved.** Each of the 8 files now carries
  `OpenJPH Ver 0.33.0.` in its COM marker. That is consistent with unchanged
  decode digests and a COM-only byte change, and it matches
  `docs/lld/corpus.md:491`.
- **Pins.** `scripts/corpus_synth.py:1416` is `"0.33.0"`, and
  `.github/workflows/ci.yml:320` is `--branch 0.33.0`.
- **Docs that name an OpenJPH version** (`docs/lld/codecs.md:395`,
  `oracle.md:620`, `corpus.md:71`, `docs/spikes/A1-*`, `AS_BUILT.md:2979`,
  `CHANGELOG.md:371`, `crates/ocelli-codec/tests/htj2k.rs:65`) are historical
  measurements against 0.31.0 or the 0.26.3 lineage, and remain true as
  records. `docs/SOURCE-POLICY.md:316` and `pin_and_size_check.py:200` refer
  to the 0.26.3 licence tag, which is unrelated. None needs a correction. The
  missing current-state note is S5.

## Guard census

The census is green and the recorded `entry_sites` are equal to the
computed counts, which the census checks for equality. The declarations,
probes and standing tests behind each change:

| Entry | Change | Justification |
|---|---|---|
| corpus | 49 to 51 | declared in the entry, with two named tests in `test_video_corpus.py` |
| video-synth | 22 to 46 | declared, with the named classes in `test_video_synth.py` |
| video-corpus-audit | 33 to 34 | declared, with the named test |
| decode-graph | to 40 | 23 probes, all red for reason, no declaration (S3) |
| pins | to 103 | 46 probes, all red for reason, including the 7 new mpeg2 probes, no declaration (S3) |

`constants_count` rose from 51 to 57 with the new `DECODE_ALLOWED`,
`DECODE_FEATURES`, `VIDEO_ALLOWED`, `DECODER`, `NEGATIONS` and
`NEGATION_WINDOW` digests. `DECODE_EXPORTS` was re-digested under the
operator's F-249 ruling.

## Ledger

The BACKLOG, SPRINT_PLAN and TRACKER files are unchanged in this sprint
diff, so none of the integrated work has moved a ledger status.

**Every story not yet done needs the common completion set**:

- a final review with 0 defects and 0 smells in `.claude/reviews/`
- the feature profile on the integrated tree
- an acceptance inventory
- BACKLOG `done`, a CURRENT_SPRINT status, a TRACKER row and an AS_BUILT
  entry
- the LLD and the user documents
- run state `completed`

The table lists only what each story needs beyond that set.

| F-ID | CURRENT_SPRINT | BACKLOG | Run state | In tree | What else completion needs |
|---|---|---|---|---|---|
| F-202 | pending | pending | integrated | yes | AC11's decode accept path, gzip ceiling and history (D3). D-34 and D-35 moved off "Planned" (S1). Remote rows that F-247 waits on |
| F-241 | in-progress | in-progress | in-progress | yes | Safari, the deferred measurements and benchmark acquisitions, a green CI `video-browser` (D1, D2), the D-32 or new role row (D4), attribution of the video growth (D5) |
| F-242 | pending | pending | in-progress | yes | The deviation row (D4), the CI mpeg2 build (D1), folder-viewer browser MPEG-2 identity cases (D2), the build-targets corrections (D5), the mpeg2 record provenance (S2), a final review after lazy-D pass 2's 3 smells, AC13 under the operator ruling |
| F-245 | in-progress | in-progress | in-progress | yes | AC8 on an idle host |
| F-246 | pending | pending | carried | no | A reason under "Carried forward from S48", and CURRENT_SPRINT set to carried (S6) |
| F-247 | pending | pending | integrated | yes | Remote rows after F-202, final review |
| F-248 | pending | pending | integrated | yes | Status move only, since its forget-repair pass 5 is clean |
| F-249 | pending | pending | **pending** | yes | Run state reconciled (D7). page-remote pass 5 was 0D 0S with 2 nits, which need a clean pass |
| F-250 | pending | pending | **pending** | yes | Implementation reviews copied into the canonical index, run state reconciled (D7) |
| F-263 | pending | pending | integrated | yes, phase 1 | Phase 1 acceptance only (phases 2 and 3 are F-283 and F-284 in S49) |
| F-265 | pending | pending | integrated | yes | Final review |
| F-270 | in-progress | in-progress | in-progress | yes | Quiet AC12 acceptance |
| F-271 | done | done | completed | yes | Consistent, TRACKER and AS_BUILT present |
| F-273 | carried | pending | carried | no | Consistent with the vocabulary, since BACKLOG has no `carried` value. Reason present |
| F-274 | pending | pending | integrated | yes | Final review |
| F-275 | pending | pending | integrated | yes | Final review |
| F-277 | in-progress | in-progress | in-progress | instrument only | The baseline acquisition, which is deferred by the operator |
| F-278 | carried | pending | carried | no | Consistent, reason present |
| F-279 | pending | pending | integrated | yes | Final review |
| F-280 | pending | pending | integrated | yes | Final review |
| F-281 | done | done | completed | yes | Consistent |
| F-282 | done | done | completed | yes | Consistent (N4) |

## Verdict

**Not clean: 7 defects, 8 smells, 5 nits.**

- The repository's hard rules hold.
- The toolchain change is exactly what was described, and correct.
- The census is sound.

What blocks:

- two CI browser suites that will fail on a fresh runner (D1, D2)
- a size note with false arithmetic and a decode record that skipped its
  required accept path (D3)
- a worker-role departure from HLD §21 with no deviation row (D4)
- an LLD that contradicts the records (D5)
- a whole-sprint review and `gate --sprint` taken while 16 stories are
  still open, with no receipt for the tree (D6)
- two stories whose code is integrated while their run state says
  `pending` (D7)
