# F-242 lazy MPEG-2 module and MONOCHROME2 slice, S49 review pass 1

Reviewer: Claude, independent microscope pass, `--completed` audit. Nothing was fixed. The implementer of the S48 fix rounds was GLM, and this reviewer wrote none of the reviewed code.

- Worktree: `/private/tmp/claude-501/-Users-atulsharma-Documents-projects-tensorbee-ocelli/f638385a-d9ba-4cde-bc7c-e411a22f7014/scratchpad/rev-f242`, detached at `410a747f` (S49, open the sprint)
- Tree: `ec36c10fc8abb70f12c01cdc4cffe8a24e213725` (`git write-tree`, the same before and after every mutation, and `git diff --quiet` clean both times)
- Untracked in the worktree and outside the tree: a `node_modules` symlink to the main checkout's, `target`, `target-wasm`, and this record
- Scope: `crates/ocelli-wasm/src/session.rs`, `video.rs`, `video/query_engine.rs`, `video/video_glue.rs`, `crates/ocelli-codec/src/video/mpeg2/output.rs`, `packages/core/src/video.ts`, and the page's video reply path in `examples/folder-viewer/src/page.html`, read by range

## Commands

Host runs used `CARGO_TARGET_DIR=<worktree>/target`. wasm32 runs used `<worktree>/target-wasm` with `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--cfg web_sys_unstable_apis"`. All ran serially. No browser suite and no wasm-pack.

| Command | Executed now | Exit and observation |
|---|---|---|
| `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker --lib` | yes | 0, 252 passed |
| `cargo test -p ocelli-wasm --no-default-features --features video-worker` | yes | 0, lib 232, committed_shape_independent 5 |
| host `cargo clippy ... --features video-worker --all-targets -- -D warnings` | yes | 0 |
| host `cargo clippy ... --features mpeg2-worker --all-targets -- -D warnings` | yes | 0 |
| wasm32 `cargo clippy ... --features video-worker --no-deps -- -D warnings` | yes | 0 |
| wasm32 `cargo clippy ... --features mpeg2-worker --no-deps -- -D warnings` | yes | 0 |
| `npx vitest run packages/core/src/video.test.ts` | yes | 0, 224 passed |
| scratch vitest over the page's own `requestGrey`, see D1 | yes, file removed after the run | 0, outcomes logged |
| `python3 scripts/prose_check.py` | yes | see the end of this record |

## Pass D-2 findings

| D-2 | Status | Evidence |
|---|---|---|
| S1 held-frame counters | **Closed** | The test is now `a_monochrome2_shown_index_answers_the_held_frame_predicate` (`crates/ocelli-wasm/src/video.rs:4873`). The counters are gone, and the doc at `:4863-4870` says it asserts the predicate and "counts no decodes and its name claims none". The predicate it asserts at `:4895` is the one the glue asks at `video_glue.rs:954`. M10 turns it red. See N2 for one residual tautological assertion. |
| S2 named Monochrome refusal unpinned | **Closed** | `a_one_sample_context_refuses_by_the_monochrome_variant_and_a_two_sample_one_by_sample_shape` (`query_engine.rs:1827-1907`) asserts `PointRefusal::Monochrome` and `RegionStop::Monochrome` on a one-sample context, and `SampleShape` on a two-sample one. R1 now turns it red. See N1 for the boundary below one sample. |
| S3 draw test finds pixels by checked values | **Closed** | `video.rs:5070-5081` now finds the 78 and 16 positions in `buffers.planes`, the `visible_luma` crop `decode_rust` wrote, before the draw. M7r (rounded range expansion) turns it red by its own assertion at `:5088`: left `[72, 72, 72, 255]`, right `[78, 78, 78, 255]`. (78 - 16) * 255 / 219 is 72.19, which rounds to 72, so the failure is the expected one. |
| N1 "carries no photometric" | **Closed** | README.md:341-343, use.html:537 and more.html:184 now say "has no instance declarations, so it is treated as YBR_PARTIAL_420 and its photometric reads so". |
| Observation R5 | Still open, not counted | Replayed: the mono branch's viewport-id check at `session.rs:214` can return `true` with all 252 tests green. Unreachable through `land_luma`, as before. |

ABC pass 4 S1 (the bare stream's colour) is also closed: `an_accepted_bare_mpeg2_open_converts_one_pixel_in_its_own_studio_range` (`video.rs:5337`) kills the replayed MA2.

## Acceptance challenged

- **Plan item 5 and AC7's page clause** (`.claude/plans/F-242-design.md:88` and `:173`): a MONOCHROME2 MPEG-2 file is drawn as its Y plane through the monochrome chain in the folder viewer, and the page says chroma was not drawn. Independently derived case: a monochrome video row receiving the native process's one-channel reply. Expected: accepted with `channels` 1. Observed: refused. See D1.
- **CURRENT_SPRINT.md:43's claim** that "a MONOCHROME2 MPEG-2 file still does not paint because the page refuses a one-channel video reply". **Confirmed** with code and a run. See D1.
- **The named refusal**: one sample per pixel against two and against fewer than one. See S2 closed and N1.
- **The identity window**: PS3.3 C.11.2.1.2.1 with c 128 and w 256 gives ((x - 127.5) / 255 + 0.5) * 255 = x, so stored 78 draws 78. The draw test's expectations match the hand computation.

## Defects

### D1, the folder viewer refuses every MONOCHROME2 video reply, and its own facts line says the Y plane is drawn

**Where**: `examples/folder-viewer/src/page.html:7136-7137` and `:7143-7145`, with the facts line at `:11621-11623`

**What**: `requestGrey` refuses any video reply whose `X-Ocelli-Channels` is not 3 (`:7136-7137`), and then refuses any reply whose channel count is not 3 for a colour row and 1 for a monochrome row (`:7144`). `prepareVideoRow` marks a MONOCHROME2 source's row `colour: false, monochrome: true` (`:1781-1784`). So no channel count can pass both checks for a MONOCHROME2 video. The local process answers such a frame with one channel: `video_upload.rs:536-548` holds it through `preview::held_from_video_luma` (`preview.rs:964`), a one-sample MONOCHROME2 frame, and `examples/folder-viewer/tests/preview.rs:8720` asserts `X-Ocelli-Channels: 1` for a mono frame. Meanwhile `videoSourceText` (`:11621-11623`) puts "MONOCHROME2: the Y plane is drawn through the monochrome chain" into the header sheet's stream facts for the same file whose cell reads "The video preview grid did not match its source."

**Trigger**: open any MONOCHROME2 MPEG-2 file in the folder viewer, for example the corpus row `video_mpeg2_es_mono2.dcm` (`docs/lld/corpus.md:284`).

**Expected**: the reply is adopted with one channel and painted through the monochrome chain, plan item 5 (decided by the operator, question 2) and AC7, and the facts line is then true.

**Actual**: reproduced through the page's own `requestGrey`, extracted by the `page-video.test.ts` harness with `image.info = { colour: false, monochrome: true }` and a 2 by 1 reply:

- channels 1: `VideoUnavailable: The video preview grid did not match its source.`
- channels 3: `Error: the preview response did not match the frame`

**Why it is wrong**: plan item 5 and AC7. The header sheet's sentence is a false claim on screen, because the frame it describes is never drawn.

**Scope and regression**: present on HEAD. README.md:333-335, use.html:294 and more.html:184 state the limit honestly, and CURRENT_SPRINT.md:43 carries it, so the user docs are not stale. The defect is the behaviour against item 5 and the facts line. The smallest regression is a `page-video.test.ts` case: `requestGrey` on a video image with `info: { colour: false, monochrome: true }` and an `X-Ocelli-Channels: 1` reply of width times height bytes resolves with `channels` 1, and the same with `X-Ocelli-Channels: 3` refuses. A browser case over the corpus mono clip that reads a stored Y value back from the painted cell would pin the whole route.

### D2, the plan's carried list omits the MONOCHROME2 page gap

**Where**: `.claude/plans/F-242-design.md:434-461`

**What**: the section says "The S48 whole-sprint review found the story incomplete. These remain." and lists AC9, AC7's native frame codes, AC5, AC14, AC13, AC16 to AC18, F-241 and this review. It does not list D1, which is AC7's page clause and item 5's folder-viewer half. `:436-437` says MONOCHROME2 is "integrated and reviewed", which is true for `@ocelli/core` and false for the folder viewer.

**Trigger**: read the plan's carried list as the story's remaining work, as `/complete-feature` and the next implementer will.

**Expected**: the list names the page's one-channel refusal as open beside the AC7 native row.

**Actual**: only CURRENT_SPRINT.md:43 carries it.

**Why it is wrong**: a claim in prose that is false by omission. The plan is the record a story is closed against.

**Scope and regression**: prose only. One bullet under "Carried to S49" naming AC7's page clause and `page.html:7136-7137` closes it.

## Smells

None.

## Nitpicks

### N1, the named refusal's lower boundary is unpinned at variant level

`crates/ocelli-wasm/src/video/query_engine.rs:242`. Mutation R1b changes `context.samples.len() == pixels` to `<= pixels`, so a buffer shorter than one sample per pixel is named `Monochrome` instead of `SampleShape`. All 252 tests stay green, because both variants map to wire code 21 and the S2 test checks only exactly one and exactly two samples per pixel. Nothing observable changes on the wire today, so this does not block. A third case in the S2 test, a context of one sample fewer than the pixel count asserting `SampleShape`, would pin it.

### N2, the held-frame test's second assertion cannot fail

`crates/ocelli-wasm/src/video.rs:4898-4902`. `committed_bits(&session)` is compared before and after `held_frame_committed(&session, ..)`, which borrows the session immutably and has no interior mutability path to `stored_samples`, so the assertion holds by construction. Its message, "the held frame is still the committed one", reads as a check of the held-frame route. The test is still load-bearing through its first assertion (M10). Deleting the second assertion, or saying in the message that it checks the predicate has no side effect, would be honest.

## Mutations

Each file was copied to `.claude/scratch/rev/saved/`, mutated by an exact single-occurrence replace, run with `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker --lib`, restored with a copy and checked with `filecmp` byte comparison. No git checkout, restore or stash was used.

| # | File | Mutation | Result |
|---|---|---|---|
| M10 | session.rs:214 | one-sample admission disabled (`if false && ..`) | **red**: `a_monochrome2_shown_index_answers_the_held_frame_predicate` |
| R1 | query_engine.rs:242 | named Monochrome check disabled | **red**: the new S2 variant test |
| R1b (new) | query_engine.rs:242 | `== pixels` becomes `<= pixels` | all green (N1) |
| M7r | video.rs:2351 | rounded range expansion in `land_luma` | **red**: the draw test by its own assertion, the colour-file Y-plane test, the odd-size test |
| M5b | query_engine.rs:899 | Point `Monochrome` maps to InvalidQuery | **red**: the unit wire test and the end-to-end adapter test |
| MA2 | video.rs:1011 | absent MPEG-2 description defaults to BT.709 full range | **red**: the bare-stream pixel test |
| R5 | session.rs:215 | mono branch ignores the viewport id | all green (carried observation) |

7 mutations: 5 killed, 2 survived (N1 and the carried R5).

## Counts

Defects 2, Smells 0, Nits 2.

## Verified clean

- The plain `video-worker` build compiles no Monochrome code: every variant, the `validate_frame` branch, the match arms and the S2 test are `#[cfg(feature = "mpeg2-worker")]`, and the plain suite and clippy are clean on host and wasm32.
- `visible_luma` (`crates/ocelli-codec/src/video/mpeg2/output.rs:112-143`) refuses zero size, a visible size larger than the frame and a Y plane whose length disagrees, reserves before clearing, and copies the top left crop row by row.
- `decode_rust` (`video.rs:1215-1239`) takes the luma crop only for `monochrome2()`, and `open_mpeg2` (`:1148`) exempts only a one-sample declaration from the odd-size refusal.
- `land_luma` (`video.rs:2324-2366`) writes one exact `f32::from(u8)` per stored byte with checked lengths and releases its slot on every refusal path.
- `readMetadata` (`packages/core/src/video.ts:2900-2906`) refuses any photometric other than the two named values, and its tests pass.
- The user docs' MONOCHROME2 sentences in README.md, use.html and more.html match the tree, including the folder viewer's limit.

## Limitations and handoff

- No browser suite, no wasm-pack and no corpus run. D1 was reproduced through the page's extracted `requestGrey` in a jsdom sandbox, not in a browser, and the facts line's display beside the refused cell was read from `page.html:11652-11654`, not observed.
- The video glue compiles for wasm32 alone, so the held-frame shortcut itself is exercised only by the browser suite, which this pass did not run.
- D1 needs a page change and its regression, and D2 a plan bullet. A further independent pass should review that repair. This record is a bounded review of the listed scope and not a statement that F-242's acceptance is complete. AC5, AC7's native row, AC9, AC13, AC14 and AC16 to AC18 stay open as the plan carries them.
