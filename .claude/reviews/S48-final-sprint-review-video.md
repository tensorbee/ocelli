# S48 final whole-sprint review, aspect video and MPEG-2

**Reviewed**: HEAD e358faa6 (`e358faa66b8b8f91e5a9ffd43eae4bf65061431a`) and its tree `bffd6b7b9ba0f7b05b7a358d71e65e98a441441d`, branch `sprint/s48`, working tree and index clean at the start and end of the pass. Scope `git diff main..HEAD` restricted to video and MPEG-2.
**Author / reviewer**: the diff was written by GLM and Codex workers under the coordinator. This pass is by a Claude microscope subagent that wrote none of it and none of the earlier S48 records. Read-only on the tree. No cargo, npm, node, wasm build or `bin/ocelli.sh` was run because `gate --sprint` was running in this tree.
**Result**: 2 defects, 1 smell, 2 nitpicks

## Scope

`crates/ocelli-codec/src/video/` (the MPEG-2 decoder lives there, not in `ocelli-dicom`, which holds only `video_stream` and its tests), `crates/ocelli-wasm/src/video.rs` under `video-worker` and `mpeg2-worker`, `packages/core/src/video.ts` and `video.worker.ts`, the folder viewer's `video_source.rs` and the page's video frame fetch, `bin/ocelli.sh` `wasm`, `wasm-video` and `wasm-mpeg2`, `ci/wasm-video-size.json`, `ci/wasm-mpeg2-size.json`, `scripts/pin_and_size_check.py`, `scripts/decode_graph_check.py`'s mpeg2 pin, `.github/workflows/ci.yml`, the twelve video corpus rows, D-32, D-34 and D-35, `docs/lld/build-targets.md` size sections, and README, `use.html` and `more.html`. F-241 and F-242 carried to S49, so only "claims done" and "quietly wrong" were judged, not acceptance.

## Acceptance challenged

- F-242's governing rule through the library seam: the plain video build's MPEG-2 path refuses with code 3 and a sentence naming the MPEG-2 module (`video.rs:181`), and `video.worker.ts:114` `loadModule` has no fallback import, so a missing or wrong MPEG-2 module fails `start` rather than loading another module. No quietly wrong route found.
- Composition of the documented instance route with `VideoSource.open`, which no slice test combines. Found D2.
- MONOCHROME2 in the folder viewer: `page.html:7130` to `:7135` refuses any reply whose `X-Ocelli-Channels` is not 3 with "The video preview grid did not match its source.". README `:333` to `:335`, `use.html:294` and `more.html:184` all say the folder viewer does not display it, and all three say `@ocelli/core` draws the Y plane from an instance. `video.rs:1261` and `:1705` agree: one sample per pixel on an instance is MONOCHROME2, and a raw open stays YBR_PARTIAL_420.
- The size records against each other and against `bin/ocelli.sh`. Found S1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `python3 scripts/deviation_check.py` | HEAD tree | now | 0, 35 deviations |
| `python3 scripts/prose_check.py` | HEAD tree | now | 0, clean over 1977 files |
| `python3 scripts/source_provenance_check.py` | HEAD tree | now | 0, clean over 3116 files |
| Driver importing `pin_and_size_check`, `VIDEO_BUDGET`/`MPEG2_BUDGET` and both `*_PKG` repointed at copies of the two records and 3,000,000-byte dummy modules in this reviewer's scratch `video-review/` | `ci/wasm-video-size.json`, `ci/wasm-mpeg2-size.json` at HEAD | now | `accept_video_budget()` returns `[]` and drops `artifact_sha256`, `cause`, `ceiling_bytes`, `deltas`, `measured_history`, `previous_record`, `source_provenance`. `accept_mpeg2_budget()` drops nothing |
| `int(2943774 * 1.05)` against the record's `ceiling_bytes` | video record | now | 3090962, equal |
| `int(3177941 * 1.05)` | mpeg2 record | now | 3336838, no `ceiling_bytes` field in that record |
| `git grep` of every size figure outside `ci/` and `.claude/` | HEAD | now | `bin/ocelli.sh:864`, `ocelli-dicom/Cargo.toml:38`, `build-targets.md:1022` to `:1027`, `codecs.md:2808` and `CURRENT_SPRINT.md:176` agree with the two records |
| `awk` over `BACKLOG.md` F-241, F-242 | HEAD | now | `in-progress` and `pending`. No tracked prose claims either done (`git grep` for done/complete/closed/delivered beside both IDs) |

## Defects

### D1, the library's decode split says all video uses the browser decoder

**Where**: `README.md:801` to `:802`, and `examples/folder-viewer/src/more.html:586` ("For video, the worker supplies I420, NV12 or I420P10 planes and the local process owns conversion")
**What**: README's "Use the library" opens with "Image codecs decode in Rust, and video uses the browser's `VideoDecoder` in a worker." This sentence was added in S48 (`git diff main..HEAD -- README.md`). In the same sprint F-242 put a Rust MPEG-2 decoder in `pkg-mpeg2`, which `@ocelli/core` runs in its worker with no `VideoDecoder`. README `:336` to `:340` and `:837` to `:839` say so, and so does D-32 ("MPEG-2 is decoded in Rust by F-242 and does not take the WebCodecs route above"). `more.html:586` makes the same general claim for the folder viewer, whose MPEG-2 never reaches the worker (`use.html:294`, `video_source.rs:443`).
**Why it is wrong**: microscope section 3. A README or More sentence that the diff made false is a defect. Here the README contradicts itself and D-32.
**Evidence**: the sentences quoted against `crates/ocelli-wasm/src/video.rs:1131` to `:1160` (`open_mpeg2` under `mpeg2-worker`) and `examples/folder-viewer/src/video_source.rs:443` to `:447`.
**Scope and regression**: prose only, present at HEAD. Smallest fix is to qualify both sentences, for example "H.264 and HEVC video use the browser's `VideoDecoder` in a worker, and MPEG-2 decodes in Rust." The `prose_check` voice rules apply to the replacement.

### D2, an MPEG-2 stream is refused on a source that runs the MPEG-2 module

**Where**: `packages/core/src/video.ts:3055` to `:3069` (`startedMpeg2` is set only for a `stream` input), `:703` to `:711` (the `open` guard), and the `open` doc comment at `:670` to `:676`
**Trigger**: follow the documented route (README `:337` to `:338`, `use.html:537`). Call `loadVideo({ canvas, moduleUrl: <pkg-mpeg2 ocelli_wasm.js>, instance: <MPEG-2 Part 10 bytes> })`. Then call `source.open({ uid: "1.2.840.10008.1.2.4.100", bitsStored: 8, bytes })` on the same source.
**Expected**: the doc comment says "a source whose worker runs the MPEG-2 module decodes it by the Rust session in the worker". This worker runs the MPEG-2 module, so the open should be posted.
**Actual**: `#decodesMpeg2` is `false` because the load took the instance branch. `open` rejects before posting with `VideoControlRefused("mpeg2ModuleUrl", "an MPEG-2 stream needs the built MPEG-2 module's URL")`. That names an option `open` does not accept and this source cannot use. `source.open({ instance })` with the same bytes is not guarded and would decode.
**Why it is wrong**: the public doc comment is false for a route the user docs prescribe, and the refusal's named reason is wrong. F-242's rule is still met: no frame is wrong, the request is only refused.
**Evidence**: read from source. Not reproduced, because vitest is npm and was out of bounds. The path is deterministic: `VideoSource` is constructed only at `:3069` with `startedMpeg2`, and only the `stream` branch at `:3057` to `:3066` sets it. No case in `video.test.ts` combines an instance load with a later stream open (cases `:554`, `:563`, `:2050` to `:2085` are all stream-loaded).
**Scope and regression**: `@ocelli/core` callers of `VideoSource.open` after an instance or DICOMweb load. Smallest fix is to make the module fact three-valued (`mpeg2`, `plain`, `unknown`), set `unknown` for instance and DICOMweb loads, and refuse before the post only on `plain`. The worker's own code-3 refusal then speaks for a plain module. The alternative is to reword the doc comment to "a source the load started through `mpeg2ModuleUrl`" and document that limit. The regression test is an instance load on the mpeg2 URL followed by an MPEG-2 stream open, asserting the post or the documented refusal.

## Smells

### S1, `--accept-video` erases the video record's history and provenance

**Where**: `scripts/pin_and_size_check.py:874` to `:895`, against `ci/wasm-video-size.json`
**What**: the committed video record carries `ceiling_bytes`, `cause`, `measured_history`, `deltas`, `artifact_sha256`, `source_provenance` and `previous_record`, which the approved F-241 amendment composed by hand. `accept_video_budget` writes only `bytes`, `tolerance` and `note`, so the next `--accept-video` silently deletes the whole chain (demonstrated above). The sibling `accept_mpeg2_budget` (`:959` to `:972`) deliberately carries `cause` over for exactly this reason. This is a real trigger, not a hypothetical. `pkg-video` measures 3,087,206, which is 3,756 bytes under its ceiling (`build-targets.md:1022`), and F-241 and F-242 both resume in S49, so a video re-baseline is the likely next write to this file. Two other problems sit on the same record. `ceiling_bytes` is read by no code, since `check_video_size` recomputes `int(bytes * 1.05)` (`:860`), so it looks authoritative and would drift silently. And the record's `note` and the checker docstring (`:841` to `:842`, "the first measurement ... never edited by hand") both describe a file this record is not.
**Smallest fix**: make `accept_video_budget` carry the previous record into `previous_record` and keep `cause`, `measured_history` and `source_provenance`, as the mpeg2 path keeps `cause`. Then either drop `ceiling_bytes` or have the checker refuse a record whose `ceiling_bytes` disagrees with the computed ceiling. Add a unit case asserting that an accept keeps those keys.

## Nitpicks

- N1. `bin/ocelli.sh:835` to `:836` still says the video budget is "recorded in ci/wasm-video-size.json from its first measurement". It has since been re-baselined under F-241's amendment.
- N2. `docs/lld/build-targets.md:128` to `:133` still speaks of "a later video build arm" that "must call the shared remap helper ... when F-241 integrates". The arm landed and calls `wasm_remap_config`. The section also omits S48 review S4's rule (`pin_and_size_check.py:707` to `:716`): a present `pkg-video` or `pkg-mpeg2` directory without a `.wasm` is refused, not quiet.

## Verified clean

- The four-module split agrees across `bin/ocelli.sh` (`wasm` arm builds all four, then lints both video features on wasm32), `.github/workflows/ci.yml:413` and `:479` to `:483`, `use.html:267`, `pin_and_size_check.py` (`check_size` runs the decode, video and mpeg2 checks, and the path scan requires a present video or mpeg2 directory to hold its module), and `decode_graph_check.py:217` to `:222` (`mpeg2-worker` must be exactly `["video-worker"]`).
- The video ceiling 3090962 equals the record's `ceiling_bytes` and the checker's formula. The mpeg2 record of 3177941 matches `bin/ocelli.sh:864`'s narrative (the 3,155,038 probe over 3,090,962) and `codecs.md:2808`.
- The plain-build MPEG-2 refusal is by name, with code 3, at open (`video.rs:979` to `:981`, `:181`, `:261`). The mpeg2 build refuses odd colour sizes at open and exempts MONOCHROME2 (`:1140` to `:1157`). The worker has no import fallback.
- The folder viewer's native MPEG-2 frame path uses `decode_to`, then `visible_i420` or `visible_luma` by photometric (`video_source.rs:443` to `:447`), as `use.html:294` describes.
- MONOCHROME2 wording agrees across README, `use.html` and `more.html`, and with `page.html:7130` to `:7135`.
- No tracked prose claims F-241 or F-242 done. The backlog says `in-progress` and `pending`, and `CURRENT_SPRINT.md:179` says "F-241 is not done".
- D-32 now covers the fourth module, and its MPEG-2 sentence agrees with the code. D-34 and D-35 do not touch video beyond the video graph pin, which `decode_graph_check.py` holds. `deviation_check` passes.
- The twelve video corpus rows are synthetic with `scripts/corpus_synth.py` provenance, and the MONOCHROME2 row is `mono8`.

## Limitations and handoff

- No build, test or browser suite was run, by instruction. The current `pkg-video` and `pkg-mpeg2` byte counts were not remeasured, and `gate --sprint` will measure them. D2 is reasoned from source, not reproduced.
- The corpus rows' transfer syntax choice was not checked against PS3.5 (for example `.100` for the program stream row and `.100.1` for the TS row).
- Not a finding, a question for the coordinator. `CHANGELOG.md`'s Unreleased section has no bullet for the integrated video or MPEG-2 playback. `complete-feature` adds the bullet at completion, so carried stories have none, but `close-sprint` preflight 8 asks that Unreleased cover "every user-visible change", and this playback reaches `main` at close.
- Remediation of D1, D2 and S1 needs a fresh independent pass.
