# F-242 S49 slice A, review pass 1

Reviewer: Claude, independent microscope pass, `--working` over a worker commit. Nothing was fixed and nothing was committed. The implementer of slice A was another model, and this reviewer wrote none of the reviewed code.

- Worktree: `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f242`, branch `work/f-242-glm-s49`
- Reviewed: commit `bc5c693f6026b56f8b474396ddd77b3d255c03a2` against its parent `7c4583499c9e66b6fde289da0a0beb1658be2262`, `git diff HEAD~1`, 8 files
- Tree: `4eaf73fb397cf6ddf0689b27dc344f5362afb003` (`git write-tree`, the same before and after every mutation, and `git diff --quiet HEAD` clean at the end)
- Untracked and outside the tree: the `node_modules` symlink. A `tools/bench/node_modules` symlink to the main checkout's was added for Playwright during the browser runs and removed afterwards. `crates/ocelli-wasm/pkg-video` (gitignored) was rebuilt by this pass.
- Result: **2 defects, 1 smell, 2 nitpicks**

## Commands

Host runs used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f242`. The wasm-pack build used `target-f242-wasm`. All ran serially.

| Command | Executed now | Exit and observation |
|---|---|---|
| `cargo build -p ocelli-folder-viewer --release` | yes | 0 |
| `bin/ocelli.sh wasm-video` | yes | 0, `pkg-video/ocelli_wasm_bg.wasm` 3,087,206 bytes |
| `scripts/video_browser_fixtures.py --out <scratch>/neg` (main checkout `.venv` python) | yes | 0, the matrix 9, matrix 65535 and declared fixtures |
| `node examples/folder-viewer/tests/browser/video.mjs` with the release binary, `corpus/data` and the scratch fixtures | yes | 0, H.264 and HEVC Main 60/60 painted, HEVC Main 10 named refusal, `video_mpeg2_es` and `video_mpeg2_ts` 60/60 painted |
| `node examples/folder-viewer/tests/browser/video-colour.mjs` | yes | 0 |
| scratch Playwright probe over `video_mpeg2_es_mono2.dcm` in the real page, see Acceptance | yes, scratch only | 0, outcomes below |
| `npx vitest run examples/folder-viewer/src/page-video.test.ts` | yes | 0, 66 passed |
| scratch vitest case appended to a saved copy of `page-video.test.ts`, restored and `cmp` clean | yes | 0, see Verified clean |
| `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker --lib` | yes | 0, 252 passed |
| `cargo test -p ocelli-wasm --no-default-features --features video-worker` | yes | 0, lib 232, committed_shape_independent 5 |
| host `cargo clippy -p ocelli-wasm ... --features mpeg2-worker --all-targets -- -D warnings` | yes | 0 |
| host `cargo clippy -p ocelli-wasm ... --features video-worker --all-targets -- -D warnings` | yes | 0 |
| `cargo fmt --all --check` | yes | **1**, see D1 |
| `cargo test -p ocelli-folder-viewer odd` | yes | 0, the two odd-size MPEG-2 tests and the 4:2:2 odd column test pass |
| `npx eslint` on the test and page, `npx tsc --build` | yes | 0 and 0 |
| `python3 scripts/prose_check.py` | yes | 0, 1999 files clean |

No wasm32 clippy was run, because the Rust changes are test-only and `#[cfg(test)]`.

## Prior findings

| Pass 1 | Status | Evidence |
|---|---|---|
| D1 page refuses every MONOCHROME2 reply | **Closed** | `page.html:7136-7138` now requires `channels === (image.info.colour ? 3 : 1)`. Observed in the real page in Chrome, see Acceptance. Mutations P1, P2 and P5 turn the new vitest case red. |
| D2 plan carried list | **Closed**, see S1 for the replacement bullet's own claim | `.claude/plans/F-242-design.md:462-467` |
| N1 lower boundary | **Closed** | R1b (`== pixels` to `<= pixels`) is now red at `query_engine.rs:1922` |
| N2 tautological held-frame assertion | **Closed** | The `committed_bits` comparison is gone. The new assertion at `video.rs:4898` is killed by H1, a scroll-index check removed from `has_committed_video_frame`. See N1 below for the predicate's other clause. |

## Acceptance challenged

- **Plan item 5 and AC7's page clause in the real page.** Neither `video.mjs` nor `video-colour.mjs` has a MONOCHROME2 case: `video.mjs:16-21` lists eight colour rows, and no browser suite opens `video_mpeg2_es_mono2.dcm`. This pass wrote a scratch Playwright probe that starts the release viewer, opens a folder holding only that corpus file, and reads the page state. Observed:
  - Row info `colour: false, monochrome: true`, photometric `MONOCHROME2`, no notice, no page error.
  - Frames 0, 7 and 31 (shown through `showIndex`) paint at 720 by 576. Every canvas pixel is grey and opaque, and the canvas red plane's SHA-256 equals the SHA-256 of the adopted reply bytes for each frame, so the canvas is the one-channel reply.
  - The reply at the page's own window is `X-Ocelli-Channels` 1, auto window `image`, WL 128 WW 1 LINEAR_EXACT.
  - Requesting the same frame through `requestGrey` with an explicit LINEAR c 128 w 256 window, which is the identity by PS3.3 C.11.2.1.2.1, gives bytes whose SHA-256 is `9ff512b1...4614409`, exactly the corpus gold `y` digest for frame 0 in `video_mpeg2_es_mono2.gold.json`. Its values are 16 (2048 pixels) and 128 (412,672 pixels), studio-range stored values unchanged, so no range expansion and no colour route.
  - The header sheet's facts line reads "MONOCHROME2: the Y plane is drawn through the monochrome chain, and the stream's chroma was decoded and not drawn."
  - So the page clause holds today. The plausible wrong behaviours this rejects: a refused cell, a 3-channel reply, a range-expanded Y plane, and a canvas that is not the reply.
- **Every refusal the page made before.** A colour row with a one-channel reply, a mono row with a three-channel reply, a mono row whose grid is not the source's visible size, and a mono row whose body is short, all checked by the scratch vitest case. See Verified clean.

## Defects

### D1, `cargo fmt --all --check` fails on the slice's new test code

**Where**: `crates/ocelli-wasm/src/video/query_engine.rs:1928-1936`

**What**: the new below-one-sample `evaluate_region(...)` call is written one argument per line, and rustfmt wants it on one line. `cargo fmt --all --check` exits 1 with `Diff in .../query_engine.rs:1925`. The parent's copy of the file, extracted with `git show HEAD~1:...` and checked with `rustfmt --edition 2024 --check`, exits 0, and HEAD's copy exits 1, so the slice introduced it.

**Why it is wrong**: `fmt` is the first floor gate in `bin/ocelli.sh:58`, so CI and `gate --floor` are red on this tree.

**Scope and regression**: present on HEAD. `cargo fmt -p ocelli-wasm` fixes it. No behaviour change.

### D2, CURRENT_SPRINT.md and use.html still describe the route the slice changed

**Where**: `docs/sprints/CURRENT_SPRINT.md:43`, and `examples/folder-viewer/src/use.html:294`

**What**: CURRENT_SPRINT.md:43 says "a MONOCHROME2 MPEG-2 file still does not paint because the page refuses a one-channel video reply". The probe above shows it paints, so after this slice the sentence is false. Separately, use.html:294, in the paragraph the slice edited, says each frame request "crops it with `mpeg2::output::visible_i420` and converts it through `ColorTransform::map_video_planes`" and then that a MONOCHROME2 file displays. A MONOCHROME2 frame takes `visible_luma` (`examples/folder-viewer/src/video_source.rs:446-447`) and no colour transform, so the paragraph now tells a reader the displayed mono file goes through the colour crop and conversion.

**Why it is wrong**: a false claim in prose, microscope section 3. use.html is one of the three always-in-scope documents, and CURRENT_SPRINT.md is the sprint record the next task reads.

**Scope and regression**: prose only. The use.html half was already inexact for the native mono route before the slice, and the slice made it the description of a displayed feature. CURRENT_SPRINT.md may be the lead's to edit rather than the implementer's. The fix is one clause each: "crops it with `visible_i420`, or `visible_luma` for a MONOCHROME2 file, and converts a colour frame through ...", and the sprint line rewritten to say the page now paints it.

## Smells

### S1, AC7's page clause has no tracked browser observation, while the plan says it holds

**Where**: `.claude/plans/F-242-design.md:462-467`, with `examples/folder-viewer/tests/browser/video.mjs:16-21`

**What**: the new carried bullet says the fix is "pinned by the `page-video.test.ts` regression, so plan item 5 and the page clause of AC7 hold for the folder viewer". The regression drives the extracted `requestGrey` in jsdom with a 2 by 1 reply. It does not reach `/video-want`, the native luma hold, the video cache, the paint or the header sheet, and no browser suite opens the mono clip. The behaviour is correct today, by this pass's scratch probe, but nothing tracked would go red if a later change broke the one-channel video paint, for example in the video paint path or the native hold.

**Failure mechanism**: AC7's evidence column names a test file, and the claim of closure rests on a reviewer's untracked probe. The pass 1 record's suggested regression included a browser case over the corpus mono clip, and the slice did not add it.

**Smallest regression**: a MONOCHROME2 row in `video.mjs` over `video_mpeg2_es_mono2.dcm` that shows a few shuffled frames and asserts the adopted bytes at an identity window match the gold `y` digest (or a stored value read back from the painted cell), that the canvas equals the reply, and that the facts line carries the chroma sentence. Until then the plan bullet should say the page clause was observed by review and is not yet pinned in a browser suite.

## Nitpicks

### N1, the held-frame predicate's `shown` clause is pinned nowhere

`crates/ocelli-wasm/src/video.rs:1861`. Mutation H2 removes `shown == Some(index) &&` from `held_frame_committed`, and all 252 mpeg2-worker tests stay green, because every call in the suite passes `shown` equal to `Some(index)`, including the slice's new assertion at `:4898`. Pre-existing and not introduced by the slice, whose doc comment at `:4866-4871` describes accurately what it asserts. `assert!(!super::held_frame_committed(&session, None, 0, epoch))` after the landing would kill it.

### N2, a colour row's one-channel refusal is unpinned at the grid check

`examples/folder-viewer/src/page.html:7138`. Mutation P3 changes the colour arm to `image.info.colour ? channels : 1`, and all 66 tests stay green. The reply is still refused, by the second check at `:7145` with "the preview response did not match the frame" after reading the body, instead of the grid sentence with the body cancelled. Behaviour of the unmutated page is right (scratch case below). A colour-row case asserting the grid sentence and `cancel` on a one-channel reply would pin it.

## Mutations

Each file was copied to the scratch `saved/` directory, mutated by an exact single-occurrence replace, the narrowest suite run, then copied back and checked with `cmp`. No git checkout, restore or stash was used. Page mutations ran `npx vitest run examples/folder-viewer/src/page-video.test.ts`. Rust mutations ran the mpeg2-worker lib suite.

| # | File | Mutation | Result |
|---|---|---|---|
| P1 | page.html:7138 | revert to `channels !== 3` | **red**: the new D1 case |
| P2 | page.html:7138 | `(channels !== 1 && channels !== 3)` | **red**: the new D1 case (mono 3-channel reply falls to the second check's plain Error) |
| P3 | page.html:7138 | colour arm `? channels : 1` | green (N2) |
| P5 | page.html:7138 | mono arm `? 3 : channels` | **red**: the new D1 case |
| P4 | page.html:7145 | drop the second check's photometric clause | green, redundant for video after the first check, pre-existing, not counted |
| R1 | query_engine.rs:242 | named Monochrome check disabled | **red**: the variant test at `:1853` |
| R1b | query_engine.rs:242 | `== pixels` to `<= pixels` | **red**: the new below-one-sample assertion at `:1922` |
| R1c | query_engine.rs:242 | `== pixels` to `>= pixels` | **red**: the variant test and three sample-shape tests |
| H1 | session.rs:196 | scroll-index check dropped in `has_committed_video_frame` | **red**: the new assertion at `video.rs:4898` and the decode-commit test |
| H2 | video.rs:1861 | `shown == Some(index) &&` dropped | green (N1) |
| M10 | session.rs:214 | one-sample admission disabled | **red**: the held-frame test at `:4894` |

11 mutations: 8 killed, 3 survived (N1, N2, and the uncounted P4).

## Counts

Defects 2, Smells 1, Nits 2.

## Verified clean

- The page change is one expression, and the second check at `page.html:7145` still refuses any reply whose channels disagree with the row, any size mismatch and any short body, so nothing the page refused before is admitted. A scratch vitest case on a restored copy observed: a colour row with a one-channel reply refuses with `VideoUnavailable` "The video preview grid did not match its source." and cancels the body once, a colour row with a 6-byte three-channel reply is adopted, a mono row with a 2 by 2 grid against a 2 by 1 source refuses with `VideoUnavailable`, and a mono row with a 1-byte body for 2 pixels refuses.
- `prepareVideoRow` (`page.html:1781-1788`) sets `colour` from the source's photometric, and a row with no source keeps `declared` info and is refused first by `!image.video.source`, so `image.info.colour` is defined wherever the new expression reads it.
- `X-Ocelli-Channels` is read in exactly one place in the page (`page.html:7134`), and nowhere in `packages/core`. The bench runner that reads it (`tools/bench/src/runners/viewer_colour_frame.mjs:509`) serves colour stills, not video. The one-channel paint paths (`fillGreyImage` at `:7239` and the draw at `:5469` and `:7605`) handle one channel, and the probe observed them painting a video row.
- The odd-size refusals live in the native process and are unchanged: `an_odd_mpeg2_size_refuses_colour_at_open_and_plays_monochrome2` and `an_odd_mpeg2_size_plays_only_as_monochrome2` pass.
- Both colour browser suites stay green on this tree, so the change did not disturb any colour video row, the matrix refusals or the declarations control.
- The Rust doc comments the slice changed (`video.rs:4866-4871`, `query_engine.rs:1820-1828`) say what the tests assert, checked by H1 and R1b.
- README.md:333-335 and more.html:184's new sentence ("displays in the folder viewer, the page adopts its one-channel reply and draws the Y plane through the monochrome chain") are true by the probe. The rest of both MPEG-2 passages was re-read against the tree and is unchanged and still true.
- The plan bullet's description of the code ("accepts exactly one channel for a monochrome video row and exactly three for a colour row") is true. Its claim of pinning is S1.

## Observation, not counted

The mono clip's automatic window is WL 128 WW 1, because 99.5 percent of each frame's pixels are 128 and the F-227 rule (`examples/folder-viewer/src/preview.rs:1050-1052`, the 1st to the 99th nearest-rank percentile) then has no spread. The painted cell is therefore a near threshold of the Y plane. That is the documented rule applied to this content, and plan item 5 says the window decides how the frame is shown, so it is not a slice A finding. A browser case written for S1 should request an explicit identity window, or it will compare thresholded bytes.

## Limitations and handoff

- The mono paint was observed through a scratch probe, not a tracked suite (S1). Only frames 0, 7 and 31 were shown. Cine playback, the value readout and measurements on a mono video row were not exercised.
- No wasm32 clippy and no `bin/ocelli.sh wasm-mpeg2` build, because the folder viewer decodes MPEG-2 natively and the Rust changes are tests only.
- D1 needs `cargo fmt`, D2 two prose clauses (one possibly the lead's), S1 a browser case or a softer plan sentence. A further independent pass should review that repair. This record is a bounded review of slice A and not a statement that F-242's acceptance is complete. AC5, AC7's native row, AC9, AC13, AC14 and AC16 to AC18 stay open as the plan carries them.
