# F-242: the fourth lazy module, pkg-mpeg2, design note

Date: 2026-11-22. Worktree: /private/tmp/ocelli-s48-f242-s7w, read only.
Status: design note only. No source edited, no build run, nothing committed.

## 0. The decision being designed

The operator measured the step 7d tree, where `VideoSource::open` links the
Rust MPEG-2 session into the browser video module (crates/ocelli-wasm/src/video.rs:950 to :958). That build is 3,155,038 bytes against the video module's
3,090,962 byte ceiling, 64,076 over (ci/wasm-video-size.json, baseline
2,943,774 at tolerance 0.05). The operator ruled: a fourth module, loaded
only when an MPEG-2 file opens, with its own size record and budget. The
video module must not grow, and the render module (pkg) and the decode
module (pkg-decode) must stay byte-identical.

The governing decisions are D2, D3 and D5 (docs/hld/11-decision-log.md:23 to
:26): wasm-bindgen in one crate, pixels never cross the wasm and JS boundary,
one instance per worker. D3 rules out a decoder-only module that passes
frames through JS to the video worker, so the fourth module is not a decoder
companion. It is the video module's build plus the decoder, drawing inside
its own instance.

## 1. What the code says today (the evidence base)

- crates/ocelli-wasm/Cargo.toml:114 to :152. The feature ladder: `default =
  ["render-worker"]`, `render-worker` names the renderer edges, `video-worker`
  implies `render-worker` and adds ocelli-codec, ocelli-pixel, ocelli-dicom,
  serde, serde_json, ocelli-geom and the WebCodecs web-sys entries,
  `decode-worker` names no renderer. F-241's comment at :93 to :99 records the
  third module's shape.
- crates/ocelli-wasm/Cargo.toml:196. `ocelli-codec` is optional with
  `default-features = false, features = ["video"]`, so the whole video
  demuxer and decoder tree rides the one edge.
- crates/ocelli-codec/src/video/mpeg2/ (headers, idct, motion, output,
  picture, quant, session, vlc). The decoder already lives in the shared
  codec crate behind the `video` feature (crates/ocelli-codec/Cargo.toml:49),
  not in ocelli-wasm.
- crates/ocelli-wasm/src/lib.rs:64. `mod video` is compiled only under
  `feature = "video-worker"` and wasm32 or test, so the render and decode
  builds never compile the file this story changes.
- crates/ocelli-wasm/src/video.rs:29 to :31, :891 to :895, :950 to :958,
  :1090 to :1112. The 7d probe wired the session unconditionally into the
  video build. That is the 64,076 byte overrun.
- crates/ocelli-wasm/src/video.rs:84 to :85, :159 to :161, :236. The refusal
  the plain video build must restore: variant `Mpeg2`, code 3, a Display
  sentence that names F-242.
- bin/ocelli.sh:787 to :796 (wasm), :797 to :806 (wasm-decode), :809 to :843
  (wasm-video). The wasm-video arm sets the target rustflag
  `--cfg web_sys_unstable_apis` on this build only and passes
  `--no-default-features --features video-worker` with the shared remap.
- scripts/pin_and_size_check.py:774 (VIDEO_PKG), :778 to :786
  (VIDEO_EXPORTS), :788 (check_video_exports), :801 to :835
  (check_video_size), :837 to :866 (accept_video_budget), :754 and :768 to
  :769 (the check chain), :988 to :994 (--accept-video).
- ci/wasm-video-size.json. Baseline 2,943,774, ceiling_bytes 3,090,962,
  artifact_sha256 cc8dd3f96723872d4b6e02a4585d1fb0743296cdfafb6d4825b14750aa9b251f
  from release build 10dc3db1.
- packages/core/src/video.ts:132 to :137 (VideoStream.uid, caller-supplied),
  :150 to :186 (VideoSourceOptions, moduleUrl required in all three
  variants), :122 (VIDEO_LOAD_KEYS), :2870 to :2880 (loadVideo captures
  moduleUrl once, before any await), :3049 (the start request carries it).
- packages/core/src/video.worker.ts:114 to :153 (loadModule, one dynamic
  import), :187 to :193 (start loads request.moduleUrl once), :803
  (folderStart loads its own URL the same way).
- packages/core/browser/video.mjs:11 and :250. The browser suite builds and
  reads pkg-video locally, PKG_VIDEO, and the MPEG-2 refusal code 3 is
  VIDEO_MPEG2_CODE there.
- packages/wasm/scripts/stage.mjs:24 to :33, :49 to :56, :84 to :88. The npm
  package @ocelli/wasm builds only `wasm` and `wasm-decode` and stages dist
  and dist/decode. pkg-video is not shipped by the npm package today.
- scripts/package_check.py:75 to :80, :229 to :301. The packages gate
  requires the render and decode modules in dist and checks the build id's
  module digests.
- scripts/release_wasm.py:186 to :193. The release cold build digests the two
  dist modules.
- eslint.config.js:212 to :215. The three generated pack ignores.
- scripts/decode_graph_check.py:96 to :127 (check_features pins the exact
  feature sets), :165 to :186 (any feature outside the video route naming
  ocelli-codec or ocelli-dicom is refused). Run in the wasm gate arm at
  bin/ocelli.sh:436.
- scripts/guard_probe.py:250 to :260 and scripts/guards/catalogue.py:915 to
  :993. The healthy controls plant pkg-decode and pkg-video artifacts.
- The step 7 note, .claude/plans/F-242-step7-design-note.md in the canonical
  repo, sections 1b and 8, is the browser path this module plugs into, and
  its slice plan names 7e and 7f as the glue and MONOCHROME2 steps.

## 2. Point 1: the module's shape, confirmed

The recommended reading of D3 is confirmed from the code. The MPEG-2 module
is the video module's build plus the decoder, behind a new Cargo feature:

```text
mpeg2-worker = ["video-worker"]
```

- It adds no dependency edge. The decoder already rides the
  `dep:ocelli-codec` edge that `video-worker` enables (Cargo.toml:120 to
  :146 and :196), inside the codec crate's `video` feature
  (ocelli-codec/Cargo.toml:49). The resolved graph, the lock and the
  decode_graph_check `needed` sets do not move.
- The decoder calls sit under `cfg(feature = "mpeg2-worker")`. In the plain
  video build the same call sites refuse by name: `VideoRefusal::Mpeg2`,
  code 3, the Display sentence at video.rs:159 to :161 reworded from "the
  Rust decoder story F-242 adds" to "open the source with the mpeg2 build".
- This honours D3 exactly as the step 7 note section 1b designed it. The
  session, its frame and the convert and commit tail live inside the
  instance that decoded the frame, and `publishCpuConvertedRgb` publishes
  from the same linear memory (video.worker.ts loadModule names it at :135).
- It honours D5. One instance per worker, and the mpeg2 build is one module,
  not two loaded into one worker.
- It honours the feature ladder's own discipline. `render-worker` and
  `video-worker` each have a named user and a recorded module
  (Cargo.toml:89 to :99). The named user of `mpeg2-worker` is the new
  `bin/ocelli.sh wasm-mpeg2`.

One refinement to the recommended reading: the plain video module does not
refuse MPEG-2 "by name" only in the sense of the enum variant. Its refusal
message must name the remedy, the mpeg2 build, so a caller who hits code 3
knows which module to load. The step 7 note's open question Q3 is already
ruled by its own recommendation: keep code 3 as `Mpeg2(&'static str)`.

## 3. Point 2: how pkg-video's bytes stay identical

Three mechanisms, each with a proof.

1. Structural exclusion of the render and decode modules.
   `crates/ocelli-wasm/src/lib.rs:64` compiles `mod video` only under
   `video-worker`. The render and decode builds never compile video.rs or
   the mpeg2 cfg gates, so no file they compile changes. Their
   byte-identity is a property of the build graph, not of careful editing.
   The write set must not touch any file compiled into pkg or pkg-decode,
   which keeps this true.
2. Link-time stripping inside the video build. The 7d additions all move
   under `cfg(feature = "mpeg2-worker")`: the three `use` lines at
   video.rs:29 to :31, the `mpeg2` and `mpeg2_frame` fields at :891 to :895,
   the open block at :950 to :958 and `decode_rust` at :1090 to :1112. The
   fields are cfg-gated out of the struct entirely, not left as `Option`
   cells, so the plain build's struct layout and code return to the 10dc3db1
   shape. With no reachable symbol naming `Mpeg2Session`, fat LTO under the
   release profile (bin/ocelli.sh:787 to :796) strips the decoder from
   pkg-video.
3. A one-call-site seam, not scattered cfgs. `open` keeps one line where the
   feature decides: a private `open_mpeg2` under the feature and a refusal
   stub under `cfg(not(feature = "mpeg2-worker"))` returning
   `Err(VideoRefusal::Mpeg2)`. The `Mpeg2` variant stays in the enum in both
   builds, so the TS code table and the browser suite's VIDEO_MPEG2_CODE do
   not move. This reduces the places a reader must look to two, the seam and
   the feature.

Proof, in slice A's verify commands: `bin/ocelli.sh wasm-video` at the slice
A tree, then sha256 of pkg-video/ocelli_wasm_bg.wasm compared to
ci/wasm-video-size.json's artifact_sha256 cc8dd3f9. The claim is
byte-identity, not merely under-ceiling. The ongoing guard stays the 5 per
cent size check (pin_and_size_check.py:801 to :835), because a recorded hash
would fail on a toolchain change and the build is byte-reproducible per SHA
on one toolchain (packages/wasm/scripts/stage.mjs:24 to :25). Byte-identity
is proved once per slice that touches the video build, not forever.

## 4. Point 3: the build target and the size record

- bin/ocelli.sh gains `wasm-mpeg2`, mirroring wasm-video at :809 to :843:
  the same `wasm_remap_config`, the same target rustflag
  `--cfg web_sys_unstable_apis` scoped to this build (the WebCodecs bindings
  ride `video-worker` at Cargo.toml:120 to :146, which `mpeg2-worker`
  implies), `--no-default-features --features mpeg2-worker`, and
  `--out-dir pkg-mpeg2`. The arm's comment records the operator decision of
  2026-11-22 and the 64,076 byte overrun it answers.
- scripts/pin_and_size_check.py gains, mirroring the video block:
  - `MPEG2_PKG = ROOT / "crates" / "ocelli-wasm" / "pkg-mpeg2"` beside
    VIDEO_PKG (:774).
  - `MPEG2_BUDGET = ROOT / "ci" / "wasm-mpeg2-size.json"`.
  - `MPEG2_EXPORTS = VIDEO_EXPORTS` (:778 to :786). The export surface is
    identical because the feature implies video-worker, so the same six
    video exports plus the session surface are the binding text to check.
  - `check_mpeg2_size()` mirroring check_video_size (:801 to :835), chained
    at :754 and :768 to :769 beside the other two.
  - `--accept-mpeg2` mirroring `--accept-video` (:837 to :866, :988 to :994),
    writing ci/wasm-mpeg2-size.json from pkg-mpeg2 and nothing else. The
    first record is written only by that flag after a real
    `bin/ocelli.sh wasm-mpeg2`, never by hand. Tolerance 0.05, the other
    three records' value.
- ci/wasm-mpeg2-size.json is a new tracked file holding the measured bytes,
  the tolerance and the cause sentence. The cause names the operator
  decision, the measured 3,155,038 overrun of the combined build and the
  chosen split, the same honesty the video record's cause field keeps.
- scripts/tests/test_pin_and_size_check.py gains the mpeg2 mirror of the
  video block (the video plants sit at :405 to :560): a healthy
  pkg-mpeg2 plant under the new record, an oversize one, one missing a
  required export, one with the budget file deleted, one with a widened
  tolerance.
- scripts/guard_probe.py:250 to :260 adds the pkg-mpeg2 plants to the
  healthy `--with-size` control, and scripts/guards/catalogue.py adds mpeg2
  probes beside `_healthy_video_package` and its mutants (:940 to :993).

## 5. Point 4: how the shell picks the module

The facts that constrain this:

- The worker loads exactly one module, once, at the start command
  (video.worker.ts:187 to :193), and the shell posts that URL from
  loadVideo's captured option (video.ts:2878 to :2880, :3049). D5's one
  instance per worker rules out loading pkg-video and then pkg-mpeg2 in the
  same worker, and the demux runs in wasm, so a worker cannot learn the
  codec before some module is loaded. Worker-side selection is impossible
  without a second instance or without paying the decoder's bytes for every
  video. Rejected.
- Deriving the URL from moduleUrl (for example a sibling directory) invents
  a layout convention the caller never agreed to, and the glue fetches its
  .wasm relative to itself, so a substituted sibling glue is fragile.
  Rejected.
- The shell's knowledge points: for the `stream` variant, `VideoStream.uid`
  (video.ts:132 to :137) is caller-supplied metadata the shell holds before
  any load, and MPEG-2 Main Profile at Main Level is UID
  1.2.840.10008.1.2.4.100. For `instance` and `dicomweb`, the transfer
  syntax sits inside the Part 10 bytes and only the worker's seam parses it
  (the options doc at video.ts:143 to :148, and the browser suite's rule
  that production JavaScript never parses tags or sniffs DICM).

Decision: the second option plus the refusal by name.

- `VideoSourceOptions` gains an optional `mpeg2ModuleUrl` on all three
  variants (video.ts:150 to :186), and `VIDEO_LOAD_KEYS` (:122) gains the
  key. loadVideo captures it once beside moduleUrl (:2878), before any
  await, under the same mutation rule.
- Selection rule in loadVideo: if the input is a `stream` whose `uid` names
  MPEG-2, the shell starts the worker with `mpeg2ModuleUrl`, and refuses by
  name with `VideoControlRefused` when it is absent, before the canvas
  transfers. Otherwise the shell starts with `moduleUrl`, unchanged.
- An `instance` or `dicomweb` MPEG-2 source opens in whatever module was
  loaded. On the plain video build the demux names MPEG-2 and the open
  refuses with code 3 and the remedy in the message. The caller retries
  deliberately, passing the mpeg2 build's URL. No automatic retry in this
  story, because an automatic second worker with a fresh open is a new
  ownership and supersede path this story does not need.
- The start request type is unchanged. The shell posts the chosen URL and
  the worker never learns there are two builds. The worker's loadModule
  (video.worker.ts:114) is untouched.
- Withdrawn by the lead after review pass 2 (S4): a caller opens an MPEG-2
  stream with `mpeg2ModuleUrl`, and the shell refuses an MPEG-2 stream that
  names only `moduleUrl`, even when that URL is the MPEG-2 build.

## 6. Point 5: packaging, consumer proof, guards

- Shipping. pkg-video is not shipped by @ocelli/wasm today: stage.mjs:24 to
  :33 builds only `wasm` and `wasm-decode`, dist holds dist and dist/decode
  (:49 to :56), package_check.py:75 to :80 requires those, and the video
  module reaches tests and consumers as a locally built, caller-supplied
  moduleUrl (video.mjs:11 and :250). pkg-mpeg2 follows the same status in
  this story. If the operator later ships the video modules, one slice adds
  dist/mpeg2 to stage.mjs's build list, GLUE copy and build-id modules map
  (:84 to :88), to package_check.py's required list (:75 to :80) and to
  release_wasm.py's cold-build digests (:186 to :193). See open question 1.
- eslint.config.js:212 to :215 gains `"**/pkg-mpeg2/**"` beside the other
  two generated packs.
- Bindgen isolation. The gate is ci/check-bindgen-isolation.sh
  (catalogue.py:12698 to :12708). `mpeg2-worker` adds no crate and no
  wasm-bindgen use outside crates/ocelli-wasm, so the gate needs no change
  and its catalogue probes stay as they are. D2 holds.
- decode_graph_check.py. check_features (:96 to :127) pins the exact feature
  sets, so it learns the new name: `mpeg2-worker` asserted to be exactly
  `["video-worker"]`, enabling nothing of its own. The demuxer-naming loop
  (:165 to :186) allows the second video-route feature beside
  `video-worker`, so the route keeps exactly two names and a future
  `extras` feature still cannot re-link the demuxer. The wasm gate arm runs
  the check at bin/ocelli.sh:436.
- Guard probes. guard_probe.py's healthy `--with-size` control plants
  pkg-mpeg2 beside pkg-decode and pkg-video (:250 to :260), and
  catalogue.py gains the mpeg2 probes mirroring :915 to :993, so the guard
  catalogue's mutants cover the new record.
- Consumer proof. packages/core/browser/video.mjs gains PKG_MPEG2 beside
  PKG_VIDEO (:250), built by `bin/ocelli.sh wasm-mpeg2` in the suite's own
  setup. The suite opens the MPEG-2 fixture through the mpeg2 module's URL
  and asserts the drawn frames match the native held frames, and opens the
  same fixture through the plain module's URL and asserts code 3. The
  existing H.264 runs stay on PKG_VIDEO untouched, which is the regression
  proof that the plain module behaves as before.
- startup.ts:18 to :29 gains no new artifact. The video modules are
  caller-supplied URLs, not startup artifacts, and `startupArtifact` keeps
  its render and decode answers.

## 7. Point 6: the slice plan

Native steps 7a to 7c and the 7d probe are already in the tree. These slices
restructure 7d into the split, then land the glue and MONOCHROME2 inside the
new module. Each slice ends with its own review loop.

**Slice A, the split.** Write set: crates/ocelli-wasm/Cargo.toml (the
feature), crates/ocelli-wasm/src/video.rs (the cfg seam, the refusal
restore), bin/ocelli.sh (wasm-mpeg2), scripts/pin_and_size_check.py
(MPEG2_PKG, check_mpeg2_size, --accept-mpeg2), ci/wasm-mpeg2-size.json (the
first measured record), scripts/tests/test_pin_and_size_check.py,
scripts/guard_probe.py, scripts/guards/catalogue.py,
scripts/decode_graph_check.py, eslint.config.js. Tests, derived from the
rules and not from the code: the plain video build refuses an MPEG-2 source
with code 3 and the remedy-named message (native host test under
`video-worker`), the mpeg2 build opens the session and `decode_rust`
produces the visible I420 crop (native host test under `mpeg2-worker`), the
checker plants above. Verify: `bin/ocelli.sh wasm-video` then sha256 against
the record's artifact_sha256, `bin/ocelli.sh wasm` and `bin/ocelli.sh
wasm-decode` rebuilt and compared to their records, `bin/ocelli.sh
wasm-mpeg2` then `--accept-mpeg2`, `python3 scripts/pin_and_size_check.py
--with-size`, `python3 scripts/decode_graph_check.py`, the bindgen gate,
`bin/ocelli.sh test ocelli-wasm` under both feature sets, `bin/ocelli.sh
clippy ocelli-wasm`. Builds are serialized, so this slice takes the build
queue once.

**Slice B, the shell's selection.** Write set: packages/core/src/video.ts
(the option, the capture, the UID rule, the refusal), its test, and
video.worker.ts only if a shared type names the URL. Tests: a stream with
the MPEG-2 UID and no `mpeg2ModuleUrl` refuses by name before the canvas
transfers, with the option the start request carries the mpeg2 URL, an
instance MPEG-2 source on the plain module refuses with code 3, an H.264
stream is unaffected by the presence of the option. Verify: `npm run
typecheck`, `npm test`.

**Slice C, the playback glue, the step 7 note's 7e on the new target.**
Write set: crates/ocelli-wasm/src/video.rs (Buffers.planes, land_planes, the
land_frame tail), crates/ocelli-wasm/src/video/video_glue.rs (the Producer
enum, install_candidate skipping decoder_config, show's synchronous branch,
video_open_folder's kept refusal), the step 7 note's section 1b points 3 to
7 unchanged except that every mpeg2 path sits under the feature. Tests: the
step 7 note's 7e list, run under `--features mpeg2-worker`, plus the browser
suite on the F-216 host over the mpeg2 module. Verify: `bin/ocelli.sh test
ocelli-wasm --no-default-features --features mpeg2-worker`, the wasm gate
arm's clippy line, `bin/ocelli.sh wasm-mpeg2` and the size check, `npm
test`, `npm run test:video:library`.

**Slice D, MONOCHROME2.** The step 7 note's 7f under Q5's option b, inside
the mpeg2 module: draw through the monochrome route, refuse `readValue` and
`regionStatistics` by name as QueryUnavailable for a MONOCHROME2 video.

Docs land in the slice that makes each true, per the always-current rule.

## 8. Point 7: open questions

**Q1. Does the mpeg2 module ship in @ocelli/wasm, and does pkg-video ship
with it?** pkg-video is not in the npm dist today (stage.mjs:24 to :33,
package_check.py:75 to :80), so the fourth module has no shipping precedent
to copy. **Recommend** shipping neither in this story and keeping the
caller-supplied moduleUrl convention, then one later operator-ruled slice
ships both as dist/video and dist/mpeg2 with the packaging gate and the
cold-build digests extended together.

**Q2. Where does the is-MPEG-2 UID predicate live?** The shell needs the
UID set on the TS side and the Rust side has `codec_for_transfer_syntax`.
Two lists can drift. **Recommend** a single named constant pair in
packages/core/src/video.ts with a native host test in slice B asserting the
TS set equals the Rust registry's MPEG-2 entries, so the drift is caught by
a test rather than by a misrouted open.

**Q3. Automatic retry for instance and dicomweb MPEG-2?** The shell could
catch code 3 and reopen a second worker with the mpeg2 URL when
`mpeg2ModuleUrl` was provided. **Recommend** against it in this story: the
retry is a new worker with a fresh open, a new supersede and ownership path,
and the named refusal already tells the caller exactly what to do. Revisit
only if consumer feedback shows the retry is common.

**Q4. The folder destination in the mpeg2 build.** The step 7 note's Q1
ruling keeps `video_open_folder` refusing MPEG-2, because the folder page's
sources are native-produced. With a decoder now present in the module, the
refusal is a choice, not a limitation. **Recommend** keeping the refusal in
both builds this story, so the folder route stays single-decoder and the
two targets keep one decode path each.

**Q5. Is byte-identity of pkg-video enforced forever, or proved per slice?**
The operator ruled the module must not grow. A recorded sha256 assertion in
check_video_size would enforce it every run but fails on a toolchain change,
because the builds are byte-reproducible per SHA on one toolchain
(stage.mjs:24 to :25). **Recommend** proving byte-identity in slice A and in
any later slice that touches the video build, with the 5 per cent size
check as the always-on guard, and recording each proof's hash in the slice's
progress note.
