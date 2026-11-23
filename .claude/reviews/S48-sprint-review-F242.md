# S48 whole-sprint review, F-242 MPEG-2 video decoded in Rust

Reviewer: Claude, independent, reviewer A of three. Adversarial, nothing fixed, staged or committed. This file is the only write.

- Integration worktree: `/private/tmp/ocelli-s48-integration`. `git write-tree` gives `a72a12616877529149443cc75fd679dcb558fb9a`, and the working tree equals the index.
- HEAD there is `c1dd2731` ("integration: composition plus F-242, conflicts marked"), a synthetic three-commit history, not `6134e92e`. So `git diff --cached HEAD` shows only the 37-file conflict resolution. The whole F-242 delta is `git diff --cached 6134e92e`, 508 files, and that delta also carries F-241 and the other composed stories.
- Authority: the canonical plan `.claude/plans/F-242-design.md` (AC1 to AC20 and every amendment), `CLAUDE.md` and `.claude/WORKFLOW.md`.
- Scratch: `scratchpad/sprint-review-A/`. Mutations ran on a `git archive` copy of the staged tree. The integration worktree was never edited.

## Commands I ran

| Command | Result |
|---|---|
| `cargo test -p ocelli-codec --release` over mpeg2_quant, _vlc, _motion, _picture, _idct, _refuse, _session, _colour, _output and video_demux | all green: 8, 18, 23, 64, 8, 68, 49, 5, 5, 77 |
| `cargo test -p ocelli-folder-viewer --release` | green, lib 297 plus every integration target |
| AC11 mutations on the archive copy (below) | all three go red |
| `cargo tree --locked --offline -e normal`, ocelli-wasm on wasm32 with `video-worker` against `mpeg2-worker` | 112 and 112, an identical set |
| `cargo tree -p ocelli-codec` | 42 crates |
| `python3 -m unittest scripts.tests.test_source_provenance_check` | 31 OK |
| `python3 scripts/source_provenance_check.py` | clean over 2782 files |
| `python3 scripts/prose_check.py` | "voice rules clean over 1644 file(s)" |
| em-dash grep over the added lines of README, use, more, codecs, build-targets, corpus and SOURCE-POLICY | 0 |

AC11 mutations. Each was a single-match edit on the archive copy, restored afterwards and checked with `cmp`:

| Mutation | Result |
|---|---|
| M1: mismatch control removed, `quant.rs` `if false && sum % 2 == 0` | mpeg2_quant red, 5 of 8 fail |
| M2: half-sample rounding truncates, `motion.rs` `round_half_away` becomes `dividend / divisor` | mpeg2_motion red (12 fail), mpeg2_picture red (19 fail) |
| M3: field parity swapped, `motion.rs` field plane offset Top/Bottom exchanged | mpeg2_motion red (2 fail), mpeg2_picture red (18 fail) |

## AC table

| AC | Status | Evidence | Does it prove the AC |
|---|---|---|---|
| AC1 | met | `tests/mpeg2_quant.rs`: `the_intra_dc_follows_table_7_4`, `the_non_intra_sign_term_is_inside_the_formula` (default non-intra matrix), `the_division_truncates_toward_zero` (loaded matrix), `saturation_is_asymmetric`, `mismatch_control_corrects_an_even_sum_at_the_corner`, `the_non_linear_scale_follows_table_7_6` | Yes. Each value is hand-computed in its doc comment with its clause cited, and M1 goes red. No tracked review of the quant slice exists, see L3 |
| AC2 | met | `tests/mpeg2_vlc.rs`: `the_one_macroblock_stream_decodes_to_its_coefficients`, `the_same_macroblock_decodes_under_table_b15`, `table_b15_read_for_b14_is_rejected`, and `every_entry_of_figures_7_2_and_7_3_places_its_coefficient` for both scans | Yes |
| AC3 | met | `tests/mpeg2_motion.rs`: `the_horizontal_half_rounds_halves_away_from_zero`, `the_vertical_half_matches_the_transcription`, `the_both_half_sums_four_full_samples`, `the_two_tap_average_rejects_truncating_division`, `the_four_tap_average_rejects_the_nested_two_tap_route` | Yes, and M2 goes red |
| AC4 | met | `field_prediction_in_a_frame_picture_predicts_each_field`, `the_16x8_regions_of_a_field_picture_carry_separate_vectors`, `dual_prime_in_a_field_picture_combines_two_parity_predictions`, `dual_prime_in_a_frame_picture_scales_the_differential` | Yes, and M3 goes red |
| AC4a | met | `tests/mpeg2_picture.rs`: `dual_prime_predicts_both_fields_of_a_p_frame_macroblock`, `dual_prime_follows_top_field_first_zero`, `field_picture_dual_prime_predicts_both_fields_of_a_p_frame`, `a_p_second_field_predicts_from_its_own_first_field`, `a_top_second_field_predicts_from_its_bottom_first_field` | Yes on hand-assembled streams |
| AC5 | **partly met** | `tests/mpeg2_idct.rs:186` `the_4096_dc_blocks_meet_the_peak_error_limit` (requirement 4), `:216` (requirement 3), `:260` (requirement 1) | No, for requirement 2. `docs/lld/codecs.md:2058-2063` lists four Annex A requirements, and requirement 2 is conformance to IEEE Std 1180-1990: random blocks over the specified ranges, with peak, mean square and mean error statistics. No test runs it (`git grep 1180` finds only the LLD sentence). The AC also asks that each statistic be "recorded beside its limit". The LLD records only the limit ("peak error at most 1"), not the measured value |
| AC6 | met | `tests/video_demux.rs`: `ac6_all_five_containers_give_the_same_table`, `ac6_program_stream_and_bare_pes_give_the_elementary_stream_table`, `ac6_a_pack_header_read_as_a_pes_is_refused`, `ac4_mpeg_ts_across_a_pts_wrap_gives_the_mp4_table` | Yes for the `mpeg2_gop4` fixture. `docs/lld/corpus.md:363-364` records that no bare-PES or MP4 MPEG-2 corpus row exists, which is outside AC6's stated test |
| AC7 | **partly met** | `examples/folder-viewer/src/serve.rs:11070` `mpeg2_plays_in_the_local_process_in_any_order_and_container`, `video_source.rs:998`, `video_source.rs:1066` `a_monochrome2_mpeg2_frame_is_the_stored_y_plane`, `page-video.test.ts:407` (chroma-not-drawn sentence) | Only the MONOCHROME2 half and order invariance. Frame `n` carrying the embedded code `n` is not asserted natively for any clip. The native tests use the 12-frame `mpeg2_gop4`, compare frames to each other and check only `drawn[0] != drawn[5]`. The six MPEG-2 corpus clips are never decoded by Ocelli on the native target, including the interlaced frame-picture and field-picture clips the AC names. `serve.rs:11068` and `codecs.md:2897-2899` say "AC7's frame codes close at step 8", and step 8 only generated the clips. See D1 and D2 |
| AC8 | met, with a scope caveat | `packages/core/browser/video.mjs:3048` "F-242 S2 the mpeg2 module shows every shuffled index its own embedded picture", `:3155` MONOCHROME2 instance, launched with `channel: "chrome"` (`:2559`). The coordinator reports 94 of 94 | Yes for one 12-frame 64 by 64 progressive MP4 clip (`identity_mpeg2.mp4`). There is no interlaced, PS, PES or ES clip in the browser. I could not confirm the run was on the F-216 host |
| AC9 | **not met, and not run on this tree** | None. `codecs.md` has no AC9 record (`grep -n ffmpeg docs/lld/codecs.md` hits only the read-block sentence at 922) | See the AC9 section below |
| AC10 | met natively | `tests/mpeg2_refuse.rs` (68 tests) covers 4:2:2, scalable, level, `a_coded_size_outside_the_bounds_is_refused_by_name`, `a_vector_outside_its_reference_is_refused_by_name` and corrupt slices. `serve.rs:11511` `a_corrupt_mpeg2_slice_is_refused_by_name_and_keeps_held_frames` | Yes on the evidence the AC names. The wasm target names the same `structure_name()` (`crates/ocelli-wasm/src/video.rs:1160`, `:1229`), but no browser case shows a refused MPEG-2 show keeping its last frame |
| AC11 | met (this review) | M1 to M3 above | Yes. No earlier tracked review records these mutations, so this file is now the record the AC asks for |
| AC12 | met | `docs/lld/build-targets.md:507-525`, and my `cargo tree` above | Partly, as recorded. The LLD tip is `b87186f4` (through the session), before step 7 and the lazy module. My run on the final tree shows `mpeg2-worker` adds nothing over `video-worker`, which closes the gap. The LLD should name the final tree, see N3 |
| AC13 | **partly met** | `ci/wasm-mpeg2-size.json` (3,177,941, first record), symbol listing at `build-targets.md:1050-1070`, and the operator decision of 2026-11-22 | The decode module is unchanged. The video module is 3,087,206 bytes. Slice A measured the plain video build at 3,080,762, the base size, and the lead's "proving pkg-video unchanged" amendment says that a change in "the size" means the plain build changed. That is +6,444 bytes, inside the ceiling by only 3,756, and nobody has attributed it to F-242 or to the composition. No render-module figure was reported. See S3 |
| AC14 | **partly met** | `codecs.md:909-927` (editions read), the normative groundwork passes 1 to 3, and the per-slice reviews against H.262 (02/2000) | Not closed. Groundwork pass 3 says "The in-force-edition clause/page reconciliation remains an explicit AC14 obligation". The editions read are superseded (H.262 02/2000, H.222.0 08/2023). `codecs.md:923` leaves open whether 02/2012 renumbers anything. No review signs off AC14 |
| AC15 | met | `docs/SOURCE-POLICY.md:115-130`: names MY 163465-A and MY 177139-A with their 2032 and 2035 expiry, records the operator decision, says "marked for verification" and "not legal advice" | Yes |
| AC16 | **deferred, and not implemented** | none | Acquisition is deferred by operator ruling, but the plan does not record that deferral, see L2. The instrument does not exist either: no `codec.mpeg2_decode` subject is in `tools/bench`, no 300-frame 720 by 576 at 25 or 1920 by 1080 at 30 clip exists (the corpus clips are 60 frames), and `benchmarks.md` has no MPEG-2 line. WORKFLOW says a missing host "does not account for an unimplemented runner" |
| AC17 | deferred | none | Same: no browser playback measurement for MPEG-2 exists |
| AC18 | deferred | none | No F-223 video-mode run on MPEG-2 |
| AC19 | met | `scripts/tests/test_source_provenance_check.py` (31 OK), clean tracked tree, and the gate --sprint guard census | Yes |
| AC20 | met | `docs/SOURCE-POLICY.md:175` row and `:638-668`, dated 2026-11-21, no on all three questions, so not in the manifest | Yes |

### AC9 in detail

It was not run on this tree or, as far as any tracked record shows, on any other. These are not AC9:

- The coordinator's "corpus audit extracts and independently decodes all 12 synthetic video cases". `scripts/video_corpus_audit.py:211-213` decodes the extracted stream with ffmpeg (`decoded_gold`) and compares that with the gold, which ffmpeg also wrote. It is ffmpeg against ffmpeg plus a container and stream audit. Ocelli's MPEG-2 decoder is never called. The native producer, `crates/ocelli-dicom/examples/video_corpus.rs:1`, says "No image decoder".
- The browser MPEG-2 case. It reads embedded codes and pairwise-distinct digests. It does not compare planes with ffmpeg. F-241's AC12 compares worker planes with the gold's ffmpeg digests for H.264, and `identity_gold.json` already holds ffmpeg digests for `identity_mpeg2.mp4`, but no MPEG-2 case uses them.

What AC9 still needs:

1. A host harness that decodes every frame of each of the six MPEG-2 corpus clips through `Mpeg2Session::decode_to` and `mpeg2::output::visible_i420` or `visible_luma`.
2. The same frames from ffmpeg as raw planes. The gold keeps only digests, so ffmpeg has to be run again as a host tool, with its version and argv recorded.
3. For each frame and each of Y, Cb and Cr, the largest and the mean absolute difference.
4. The frame code read back from every Ocelli frame.
5. The result written into `docs/lld/codecs.md` under D14, never as equality.

Items 1 and 4 would also close AC7's native frame-code half on the interlaced clips.

## Story-level findings

### D1. Defect: the folder viewer's functional browser suite still expects MPEG-2 to be refused naming F-242

`examples/folder-viewer/tests/browser/video.mjs:20` runs `video_mpeg2_es` and `video_mpeg2_ts`.

- `:234` asserts `initial.notice` matches `/MPEG-2.*F-242/` when nothing is painted.
- `:244` asserts `notEqual(codec, "mpeg2")` once a frame paints.
- `:585` leaves MPEG-2 out of frame coverage.

Step 7 made MPEG-2 play natively, and the page no longer has an F-242 refusal sentence. The page now paints MPEG-2, so the run fails at `:244`. Past that, `:246` expects a 64 by 64 visible size, and the MPEG-2 rows are 720 by 576. So `npm run test:video:folder` (`package.json:23`) goes red on this tree.

This is the gap between slices. Step 7 replaced the refusal, step 8 generated the clips, and neither updated the one end-to-end test that feeds real corpus MPEG-2 rows through Ocelli's decoder. Neither gate --sprint nor the 94-case library suite runs it.

### D2. Defect: AC7's frame codes were split across step 7 and step 8 and closed by neither

- `serve.rs:11068` and `codecs.md:2897-2899` defer AC7's frame codes to step 8.
- Step 8 (`F-242-step8-clips-pass-3.md`) delivered clips whose evidence is an ffmpeg decode.
- No Rust test on the native target decodes `video_mpeg2_es_interlaced.dcm`, `video_mpeg2_es_fields.dcm`, `video_mpeg2_ps.dcm` or `video_mpeg2_es_mono2.dcm`.

The field-distinct bands described in `corpus.md:290-300` exist to catch a decoder that swaps parity. They are applied only to ffmpeg's output, so a parity defect in Ocelli's field-picture path on a real encoder's stream is unobserved on both targets.

### D3. Defect: the LLD contradicts the tree in four places

- `docs/lld/build-targets.md:999-1001`: "The mpeg2 record is the unmeasured placeholder until the first real build records its measurement". `ci/wasm-mpeg2-size.json` now records 3,177,941.
- `docs/lld/codecs.md:2803-2804`: "The `@ocelli/core` slices, 7d and 7e, follow a size measurement." They were superseded by the lazy module. `codecs.md` never describes the `mpeg2-worker` route, the `mpeg2ModuleUrl` and `moduleUrl` split, or the wasm MONOCHROME2 path.
- `docs/lld/codecs.md:2866-2868`: "the rule the wasm target will call in slice 7d". The wasm target already calls it (`crates/ocelli-wasm/src/video.rs:33`). The same stale future tense is at `examples/folder-viewer/src/video_source.rs:478-479`.
- `docs/lld/codecs.md:2897-2899`: "AC7's frame codes close at step 8". They did not, see D2.

### S1. Smell: three different refusal surfaces for "this MPEG-2 file is not decoded here"

The same file meets a different refusal depending on how it is opened:

| Route | Code | Wording |
|---|---|---|
| Native folder viewer decode | `video-mpeg2`, structure in `X-Ocelli-Video-Reason` | the structure name |
| `@ocelli/core` stream with no `mpeg2ModuleUrl` | `VideoControlRefused("mpeg2ModuleUrl", "an MPEG-2 stream needs the built MPEG-2 module's URL")`, `packages/core/src/video.ts:3062` | as shown |
| `@ocelli/core` instance or DICOMweb on the plain module | worker code 3 | "MPEG-2 video is not decoded in this build, reopen the stream with the MPEG-2 module" (`crates/ocelli-wasm/src/video.rs:181-184`) |

The third sentence says "stream" for an instance input, and it names neither option. The remedy there is `moduleUrl`, while the stream remedy is `mpeg2ModuleUrl`. The lead ruled that split (S4, Q3), and the docs state it, but no sentence a caller sees names the option it needs for an instance.

### S2. Smell: the folder viewer and `@ocelli/core` give different answers for one MONOCHROME2 MPEG-2 file

- Native reads the stored Y value (`serve.rs:11160` `a_monochrome2_mpeg2_file_reads_its_stored_y_values`).
- `@ocelli/core` refuses `readValue` and `regionStatistics` as unavailable.
- A raw-stream open in core treats a MONOCHROME2 file as YBR_PARTIAL_420.

README, use and more all document this, so it is not hidden. It is still a target disagreement on a measurement consumer, and it should be a named follow-up rather than left as a documented limit with no F-ID.

### S3. Smell: pkg-video grew 6,444 bytes with no attribution

The lead amendment on proving pkg-video unchanged defines the plain build as unchanged apart from panic-location line fields, and as changed if "the size" changes. Slice A measured 3,080,762. The integrated tree measures 3,087,206.

The growth may come from the sprint composition (F-202 and others) rather than F-242. Either way AC13 cannot be called met until a plain-video build of the composition without F-242 is compared. The render module figure AC13 asks for was not reported.

### S4. Smell: the plan's boundary claim depends on a deferred AC

The plan's Scope says reference pictures are "pre-sized from the sequence header and reused". Its Boundary says "Render-loop allocation: none". The session amendment (plan line 294) defers pre-sizing to AC16's speed run, and AC16 is now deferred without a recorded ruling. So the boundary row is false on this tree, and nothing schedules the work that would make it true.

### S5. Smell: the last review of two slices is not clean, and their fix rounds have no tracked review

- `F-242-lazy-ABC-pass-4.md` ends "Not clean, on one smell".
- `F-242-lazy-D-pass-2.md` ends "Not clean", with three smells and a nit.

The tree shows fixes: `query_engine.rs:1853` pins `PointRefusal::Monochrome`, and `video.rs:5335` adds the bare-stream pixel test. There is no pass 5 or pass 3 review of those fixes. `CURRENT_SPRINT.md:55` makes "its last review has no defect or smell" part of done.

### N1. Nit: `use.html` is behind the code

- `examples/folder-viewer/src/use.html:534`: "The worker decodes H.264 and supported HEVC streams in MP4 or MPEG-TS". It omits MPEG-2 through the MPEG-2 module, and which containers that route accepts.
- `use.html:267`: `gate wasm` "builds the render, decode and video packs". `bin/ocelli.sh:81` and `:451` now build the mpeg2 pack too.
- use.html does not describe the folder viewer's MPEG-2 route: local-process decode, the five containers, the colour-box and odd-size refusals, and the MONOCHROME2 sentence. The plan's user-docs section asks for "the MPEG-2 route and the functions it calls".

### N2. Nit: user docs list two MPEG-2 refusals and none of the decoder's

README `:323-329` and more.html `:184` name the colour-box contradiction and the odd colour size. They do not name the decoder's own refusals: profile other than Main, level above High, 4:2:2 or 4:4:4, scalable extension, size above the level, and corrupt slice. The brief asks that the docs say what F-242 refuses.

### N3. Nit: AC12's record names an intermediate tip

`build-targets.md:512-514` names tip `b87186f4`, before step 7 and the lazy module. My run on the final tree is clean, as above, and the record should name the final tree.

### Process observation

`WORKFLOW.md` (lines 40-45) says gate --sprint and the whole-sprint review run only once every story is completed or carried. On this tree F-202 and F-241 are open: `CURRENT_SPRINT.md:10-12` shows pending and in-progress, and the canonical copy shows F-202 in progress. So this review and the 37-of-37 sprint gate are early by the workflow's own rule, and they will need re-running after the remaining integrations.

## Always-current docs verdict

**Not current.**

- README.md and more.html are accurate about what each target does today:
  - native local-process decode in MP4, TS, PS, bare PES and ES
  - `mpeg2ModuleUrl` for a stream and `moduleUrl` for an instance or DICOMweb input
  - MONOCHROME2 drawn as Y, with core's query refusal
  - the two prepare refusals
- use.html misses the MPEG-2 container set in its video paragraph, the mpeg2 pack in `gate wasm`, and the folder viewer's MPEG-2 route (N1).
- None of the three lists the decoder's refusals (N2).
- `docs/lld/codecs.md` does not match the code (D3), and it has no AC9 record.
- `docs/lld/build-targets.md` contradicts `ci/wasm-mpeg2-size.json` (D3).
- The prose rules are clean: `scripts/prose_check.py` passes, and the F-242 prose adds no em-dash or prose semicolon.

## Ledger

`CURRENT_SPRINT.md:12` and `BACKLOG.md:388` say `pending`. The evidence supports **`in-progress`**: the decoder, the demuxers, both targets and the lazy module are implemented and largely reviewed. Nothing supports `done`.

What `/complete-feature` would still need:

1. **F-241 done first.** F-242 depends on F-241 (`BACKLOG.md:388`), and F-241 is `in-progress` (`CURRENT_SPRINT.md:11`). The user docs still call the route "the unintegrated F-241 candidate".
2. **AC9 run and recorded**, as listed above.
3. **AC7's native frame codes** on all six MPEG-2 corpus clips, interlaced frame-picture and field-picture included (D2).
4. **D1 fixed**, and the folder video suite run green on the corpus.
5. **AC5's requirement 2** (IEEE 1180 statistics) run, with the measured statistics recorded beside their limits.
6. **AC14 signed off** by a reviewer, including the in-force-edition reconciliation.
7. **AC13**: pkg-video's 6,444 bytes attributed, and the render module measured (S3).
8. **AC16 to AC18 deferral written into the F-242 plan** as an operator decision with its date. It is not there today. CURRENT_SPRINT has only general "benchmark acquisitions remain deferred" lines in F-241 and F-277 context.
9. **The AC16 instrument built**: the `codec.mpeg2_decode` subject and the 300-frame clips, so that only acquisition is deferred.
10. **Clean reviews** of the lazy-ABC and lazy-D fix rounds (S5), plus tracked review records for the decoder slices 1 to 5. No `F-242-*` review of the headers, VLC, quant, IDCT, motion or picture slices exists in `.claude/reviews/`, and the session passes start at 3.
11. **Docs and LLD fixed** (D3, N1 to N3).
12. **The feature profile** verified on the final integrated tree, then the verify ledger and provenance trailer.

## Verdict

**F-242 cannot be completed in S48 on this tree.**

What blocks it, in order:

1. F-241, its dependency, is not complete.
2. AC9 was never run.
3. AC7's frame-code half is missing natively, and the one end-to-end corpus test for MPEG-2 still asserts the pre-F-242 refusal (D1, D2).
4. AC5 is short of Annex A requirement 2.
5. AC14 is not signed off.
6. AC16's instrument does not exist, and the deferral of AC16 to AC18 is not recorded in the plan.

If F-241 cannot finish in S48, F-242 should be `carried`, with a reason under "Carried forward from S48" in `CURRENT_SPRINT.md` naming items 1 to 6. The decoder core itself is in good shape:

- AC1 to AC4a, AC6, AC10, AC12, AC15, AC19 and AC20 are met.
- The three AC11 mutations go red.
- All host suites pass on this tree.

Counts: Defects 3, Smells 5, Nits 3.
