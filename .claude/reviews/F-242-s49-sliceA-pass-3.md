# F-242 S49 slice A, review pass 3

Reviewer: Claude, independent microscope pass over the fix round. Nothing was fixed and nothing was committed. The implementer was another model, and this reviewer wrote none of the reviewed code.

- Worktree: `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f242`, branch `work/f-242-glm-s49`
- Reviewed: HEAD `405cdcb7` against `bc5c693f` (`git diff HEAD~1`, the fix round), with the whole slice `git diff HEAD~2` in view
- Tree: `fee916039d6abf370f6bef6b9ffb71a5e8de3fbb` (`git write-tree`), the same at the end, and `git diff --quiet HEAD` exit 0 at the end
- Untracked and never staged: the `node_modules` and `tools/bench/node_modules` symlinks. `corpus/data` was already a symlink to the main checkout's corpus and was left as found. The release folder viewer in `target-f242` was rebuilt from the restored tree after the last mutation.
- Result: **0 defects, 0 smells, 2 nitpicks**

## Commands

All host runs used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f242`. Browser suites ran serially. No GPU oracle job was run.

| Command | Exit and observation |
|---|---|
| `cargo fmt --all --check` | 0 |
| `cargo build -p ocelli-folder-viewer --release` | 0 |
| `cargo test -p ocelli-wasm --no-default-features --features mpeg2-worker --lib` | 0, 252 passed |
| `cargo test -p ocelli-wasm --no-default-features --features video-worker` | 0, lib 232, committed_shape_independent 5 |
| `npx vitest run examples/folder-viewer/src/page-video.test.ts` | 0, 67 passed |
| `npx tsc --build` | 0 |
| `python3 scripts/prose_check.py` | 0, 2000 files clean |
| `scripts/video_browser_fixtures.py --out <scratch>/neg` (main checkout `.venv`) | 0 |
| `npm run test:video:folder` with `OCELLI_VIEWER_BINARY`, `OCELLI_VIDEO_CORPUS=corpus/data`, `OCELLI_VIDEO_NEGATIVE_FIXTURES`, `OCELLI_VIDEO_BROWSER_REPORT` | 0, eight codec rows as before, `video_mpeg2_es_mono2: monochrome2-painted`, report `controlsPassed: true`, mono row `shown [0, 7, 31]` |
| `npm run test:video:colour` with the same binary and corpus and `OCELLI_VIDEO_COLOUR_REPORT` | 0 |
| scratch `mono-only.mjs`, the tracked `video.mjs` with absolute imports and only the mono row, used for the browser mutations | 0 on the unmutated tree |

How the row is invoked: `bin/ocelli.sh` does not run `video.mjs`. The arm is CI's `video-browser` job (`.github/workflows/ci.yml:422-487`), which sets `OCELLI_VIEWER_BINARY`, `OCELLI_VIDEO_CORPUS`, `OCELLI_VIDEO_NEGATIVE_FIXTURES` and `OCELLI_VIDEO_BROWSER_REPORT` and runs `npm run test:video:folder`. Its corpus step calls `case_video` for every row of `VIDEO_CASES`, and `scripts/video_corpus_cases.json:199` lists `video_mpeg2_es_mono2.dcm`, so the runner writes both `synthetic/video_mpeg2_es_mono2.dcm` and `video_streams/video_mpeg2_es_mono2.gold.json`, the two paths the row reads (`video.mjs:635-641`). The row therefore runs in that arm as invoked. This pass ran the same npm script with the same variables locally.

## Prior findings

| Pass 2 | Status | Evidence |
|---|---|---|
| D1 fmt | **Closed** | `cargo fmt --all --check` exits 0. `query_engine.rs:1928` is now one line. |
| D2 use.html | **Closed** (the CURRENT_SPRINT.md half is the coordinator's and not counted, and `docs/sprints/CURRENT_SPRINT.md:43` still says the mono file does not paint) | `use.html:294` now names `visible_luma` for a MONOCHROME2 file and scopes `map_video_planes` to a colour frame. True by `video_source.rs:446-447`, the mono arm at `video_upload.rs:536-556` that calls no colour transform, and `video_source.rs:192-198`, where `stream_colour` is called for the colour photometric only. |
| S1 no tracked mono browser case | **Closed**, residual wording in N2 | `video.mjs:275-331` opens the corpus clip through the real page and is killed by every browser mutation below. |
| N1 mutation H2 | **Closed**, a narrower survivor in N1 | H2 (`shown == Some(index) &&` dropped at `video.rs:1861`) is now red at `video.rs:4907`. |
| N2 mutation P3 | **Closed** | P3 (colour arm `? channels : 1` at `page.html:7138`) is now red on the new case "refuses a one-channel reply to a colour row with the grid sentence". |

## The new MONOCHROME2 row, challenged

- **Real page, real clip.** `newCase` starts the matched release viewer, loads the page and sets the folder input to a scratch folder holding only the corpus `video_mpeg2_es_mono2.dcm`, after asserting its SHA-256 equals the gold's `part10_sha256`. Frames 7 and 31 go through the page's own `showIndex` and the row waits for `paintedImage.frame`.
- **Canvas read.** It reads the whole canvas with `getImageData`, requires every pixel grey and opaque, and requires the red plane to equal, byte for byte, a fresh `requestGrey` reply at the page's own window, which must carry one channel.
- **Identity window.** It requests LINEAR, center 128, width 256. By PS3.3 C.11.2.1.2.1, `((x - 127.5) / 255 + 0.5) * 255 = x` for every 8-bit `x`, so the output is the stored value. The reply's own headers must echo LINEAR, 128 and 256, and its SHA-256 must equal `decoded_frames[n].y` of the gold. The gold's 60 `y` digests are all distinct, and `decoded_frames[n].n == n` for 0, 7 and 31, so indexing by frame number is right.
- **Facts.** The header sheet must say 60 samples and the chroma-not-drawn sentence.
- **Would it fail.** Range-expanded luma in the native hold (B1), a stale native frame (B2), colour noise in the page draw (B3) and a stale page paint (B4) are all red, each on the assertion meant for it, see the mutation table. B4 was red at frame 7 with frame 0 green, so it failed for staleness and not for an incidental reason. B2 was also run through the tracked file by `npm run test:video:folder` itself, exit 1 on the same assertion.
- **Limits, not counted.** The frames are 0, 7 and 31 in forward order, not shuffled. The colour MPEG-2 rows exercise shuffled order through the same `native.decode`, and only the crop differs. The comparison is Ocelli's decode against the runner's own ffmpeg decode of the runner's own encode, which this pass could not run on the Ubuntu image. The clip is flat 16 and 128 blocks, which keeps that comparison robust, but the first CI run is the evidence.

## Defects

None.

## Smells

None.

## Nitpicks

### N1, the held-frame predicate's index equality is still unpinned

`crates/ocelli-wasm/src/video.rs:1861`, with the new comment at `:4903-4906`. Mutation H2b, `shown == Some(index)` to `shown.is_some()`, keeps all 252 mpeg2-worker and 232 video-worker lib tests green, because no test asks with a shown index other than the committed one. The new comment says "the shown-index clause of the predicate is what keeps a held frame from outliving the show that committed it", and only its `None` half is now pinned. Smallest regression: `assert!(!super::held_frame_committed(&session, Some(1), 0, epoch))` after the landing.

### N2, the plan bullet still cites only the jsdom regression as the pin

`.claude/plans/F-242-design.md:462-467` says the page change is "pinned by the `page-video.test.ts` regression, so plan item 5 and the page clause of AC7 hold". The pin for the page clause is now the `video.mjs` MONOCHROME2 row, and the jsdom case drives a 2 by 1 reply that reaches none of the native hold, the paint or the facts line. One clause naming `examples/folder-viewer/tests/browser/video.mjs` fixes it.

## Mutations

Each file was copied to the scratch `saved/` directory, changed by an exact single-occurrence replace, the suite run, then copied back and checked with `cmp`. No git checkout, restore or stash was used. Browser mutations rebuilt the release viewer, because `page.html` is `include_str!` in `serve.rs:50`.

| # | File | Mutation | Suite | Result |
|---|---|---|---|---|
| H2 | video.rs:1861 | `shown == Some(index) &&` dropped | mpeg2-worker lib | **red**: `video.rs:4907` |
| H2b | video.rs:1861 | `shown == Some(index)` to `shown.is_some()` | mpeg2-worker lib and video-worker lib | green (N1) |
| P3 | page.html:7138 | colour arm `? channels : 1` | page-video vitest | **red**: the new review N2 case |
| B1 | preview.rs:987 | studio-to-full range expansion of `luma` in `held_from_video_luma` | mono row | **red**: "frame 0's identity-window reply is not the corpus gold's stored Y plane" |
| B2 | video_upload.rs:537 | mono arm decodes sample 0 for every want | mono row, and the full `npm run test:video:folder` | **red**: "frame 7's identity-window reply ..." in both |
| B3 | page.html:7253 | odd pixels' green low bit flipped in the one-channel fill | mono row | **red**: "a one-channel reply did not paint grey" |
| B4 | page.html:7239 | the first 720 by 576 one-channel fill reused for every later fill | mono row | **red** at frame 7, green at frame 0: "the painted cell is not the adopted reply" |

7 mutations: 6 killed, 1 survived (N1).

## Prose

Every new sentence in the fix round was checked. The `video.rs:4866-4872` doc comment is true: `video_glue.rs:499` and `:549` set `shown: None` at open, so "the shape the glue asks before any show" holds. The `video.mjs:266-274` comment matches what the row asserts, and its PS3.3 citation is right. The vitest case's comment is true by `page.html:7134-7140`, which decides on the headers and cancels the body. The new use.html clause is true, see D2 above. The `video.mjs:654` console line is a literal, printed only after the row returns with those frames.

## Counts

Defects 0, Smells 0, Nits 2.

## Verdict

Clean of defects and smells. The fix round closes pass 2's five findings, and the new browser row is a real observation that goes red under range expansion, a stale native frame, colour noise and a stale page paint. Two nitpicks remain, one surviving predicate mutation and one plan citation. AC5, AC7's native row, AC9, AC13, AC14 and AC16 to AC18 stay open as the plan carries them, and this record is a bounded review of slice A only.
