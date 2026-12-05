# F-241 evidence, AC18 and AC27

Reviewer: Claude, independent. Checkout `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f241-rev`, detached at `842af6ce`. Every cargo and wasm-pack run used `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f241rev`. Browser runs were serial, Google Chrome stable `158.0.8127.37` through Playwright `channel: "chrome"`. Logs are under `scratchpad/f241rev/`. No tracked file was left edited, and `git status` at the end shows only the pre-existing untracked `.venv`, `node_modules` and `tools/bench/node_modules`.

## AC18, mutations

Builds for the browser rows, run after each mutation and again after each restore, are the CI `video-browser` job's (`.github/workflows/ci.yml:476-484`): `bin/ocelli.sh cargo build --locked --release -p ocelli-folder-viewer && bin/ocelli.sh wasm-video && bin/ocelli.sh wasm-mpeg2 && npm run build -w @ocelli/core`. The AC26 mutation is in the wasm glue only, so its build skipped the viewer.

Folder run environment: `OCELLI_VIEWER_BINARY=$CARGO_TARGET_DIR/release/ocelli-folder-viewer OCELLI_VIDEO_CORPUS=$PWD/corpus/data OCELLI_VIDEO_NEGATIVE_FIXTURES=<scratch>/neg OCELLI_VIDEO_BROWSER_REPORT=<scratch>/report.json`. The negative fixtures came from `.venv/bin/python scripts/video_browser_fixtures.py --out <scratch>/neg`, exit 0. Library run environment: `OCELLI_VIDEO_LIBRARY_FIXTURES=<scratch>/libfix`.

| # | Mutation | File and line | Test command | Red line | Exit | Restore |
|---|---|---|---|---|---|---|
| M1 | Swap Cb and Cr: `(luma_at(index), cb_at(block), cr_at(block))` to `(luma_at(index), cr_at(block), cb_at(block))` | `crates/ocelli-pixel/src/color.rs:1264` | `cargo test -p ocelli-pixel --test color ybr_partial_420_converts_one_block_by_hand` | `panicked at crates/ocelli-pixel/tests/color.rs:1093:9: was (15.02829, 62.708363, 301.6287), wanted (254.44283, -0.4849587, -0.9851914)` | 101 | `git checkout crates/ocelli-pixel/src/color.rs`, then `cargo test -p ocelli-pixel --test color` 36 passed, exit 0 |
| M2 | Chroma at a 4:2:2 index: `(index / columns / 2) * blocks_per_row` to `(index / columns) * blocks_per_row` | `crates/ocelli-pixel/src/color.rs:1240` | same | `panicked at crates/ocelli-pixel/tests/color.rs:1093:9: was (-128.58908, 229.89346, -182.50887), wanted (254.44283, -0.4849587, -0.9851914)` | 101 | as M1, 36 passed, exit 0 |
| M3 | Order by decode index: `indexed.sort_by_key(\|(_, sample)\| sample.key)` to `indexed.sort_by_key(\|(decode_index, _)\| *decode_index)` | `crates/ocelli-codec/src/video/table.rs:101` | `npm run test:video:folder` (runs `examples/folder-viewer/tests/browser/video.mjs`) | `AssertionError [ERR_ASSERTION]: actual pixels disagree with selected sample` then `29 !== 30`, at `video.mjs:201` in `waitFrame`, from `codecCase` on the first case `video_h264_mp4` | 1 | `git checkout crates/ocelli-codec/src/video/table.rs`, rebuild, `npm run test:video:folder` exit 0, every H.264 and 8-bit HEVC row and both MPEG-2 rows 60/60, mono row painted, report `controlsPassed: true` |
| M4 | Close out of the finally: `let copied = copy_frame_inner(frame, folder).await; frame.close(); copied` to `let copied = copy_frame_inner(frame, folder).await?; frame.close(); Ok(copied)` | `crates/ocelli-wasm/src/video/video_glue.rs:649-651` | `npm run test:video:library` (runs `packages/core/browser/video.mjs`) | `FAIL AC26 a planted copyTo rejection closes the frame and frees the slot: planted: {"op":"planted","ok":false,"first":0,"second":1,"closed":{"afterSettle":false,"beforeNextRequest":false}}`. Also red: `D10 a synchronous copyTo throw closes the frame and the next show succeeds` | 1 | `git checkout crates/ocelli-wasm/src/video/video_glue.rs`, rebuild, the AC26 planted case reads `ok`. The suite still exits 1, see finding F1 |

All four named tests go red.

Notes on the mutations.

- M1 and M2 go red in the AC7 test the row names. M2 goes red there for a narrower reason than the fixture's doc comment gives. The AC7 fixture is one 2 by 2 block, so under the 4:2:2 index the second row reads chroma index 1, which is past the one-sample plane, and `cb.get(1).unwrap_or(0)` hands it chroma 0. The comment at `color.rs:1074-1076` says a second block beside this one exposes the defect, but the fixture has no second block. The real next-block case is caught by AC8's 4 by 4 frame, which also goes red under M2, as do AC9 and three other colour tests (6 of 36 red in `cargo test -p ocelli-pixel --test color`).
- M3 is red because the corpus clips are encoded with `bframes=2` (`corpus/data/video_streams/video_h264_mp4.gold.json` `encoder_argv`), so decode and presentation order differ. The mutation is the literal "ordering by decode index" in the one table every container shares.
- M4 is the "closed only on success" failure mode AC26's row names. The planted rejection leaves the frame open, `closed.afterSettle` and `closed.beforeNextRequest` both false.

## AC27, no software H.264 or HEVC decoder in a shipped graph

`docs/SOURCE-POLICY.md:97-138`, "Patents, and the video decoders a shipped artefact may contain": no wasm module, native binary or npm package may contain a software H.264 or HEVC decoder, including as a fallback.

Feature sets come from `bin/ocelli.sh:804-883`. `wasm` builds the default (`render-worker`), `wasm-decode` uses `--no-default-features --features decode-worker`, `wasm-video` uses `--no-default-features --features video-worker`, and `wasm-mpeg2` uses `--no-default-features --features mpeg2-worker`. **There is no `wasm-volume` case in `bin/ocelli.sh`**, so none was run. `--all-features` was added as a superset. The shipped native build is `ocelli-native` with no default features (`bin/ocelli.sh` native step 5), so both its default and no-default graphs were run. The release folder viewer was added because the browser rows ship it as a native binary.

Commands, each `cargo tree ... -e normal --prefix none --locked`, exit 0 for every one. Counts are distinct crate names.

| Graph | Command suffix | Crates |
|---|---|---|
| render module | `-p ocelli-wasm --target wasm32-unknown-unknown` | 76 |
| decode module | `-p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features decode-worker` | 95 |
| video module | `-p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features video-worker` | 112 |
| mpeg2 module | `-p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features mpeg2-worker` | 112 |
| all features | `-p ocelli-wasm --target wasm32-unknown-unknown --all-features` | 134 |
| native, default | `-p ocelli-native` | 72 |
| native, shipped | `-p ocelli-native --no-default-features` | 61 |
| folder viewer | `-p ocelli-folder-viewer` | 131 |
| union of all eight | | 159 |

The per-graph lists are in the reviewer's scratch lists, not kept.

npm. The checkout's `node_modules` is a symlink to the main checkout's install, so `npm ls --omit=dev --all` in `packages/core` and `npm ls --omit=dev --all -w @ocelli/core` both exit 1 on extraneous and missing entries from that other install, and neither describes this tree. `npm ls --omit=dev --all -w @ocelli/core --package-lock-only` reads this tree's lock and exits 0:

```
@ocelli/core@0.1.0 -> ./packages/core
  @ocelli/wasm@0.1.0 -> ./packages/wasm
  dcmjs@0.52.2
    @babel/runtime-corejs3@7.29.2
      core-js-pure@3.51.0
    adm-zip@0.5.17
    gl-matrix@3.4.4
    lodash.clonedeep@4.5.0
    loglevel@1.9.2
    ndarray@1.0.19
      iota-array@1.0.0
      is-buffer@1.1.6
    pako@2.1.0
```

13 packages, 11 of them third-party. `packages/core/package.json` declares `dcmjs` as its one dependency and `@ocelli/wasm` as its peer, and `@ocelli/wasm` declares none. None of the 13 decodes video.

Names checked. The union was grepped for `h26`, `264`, `265`, `hevc`, `avc`, `openh`, `ffmpeg`, `libav`, `gst`, `video`, `codec`, `mpeg`, `vpx`, `dav1d`, `x26`, `media` and `decode`. No `openh264`, `h264`, `rust_h265`, `hevc`, `ffmpeg`, `libav` or `gstreamer` crate appears in any graph. Every crate's `cargo metadata` description was read, and these were checked by name because their names say codec, media or decoder:

| Crate | Graphs | Purpose, from its description | H.264 or HEVC decoder |
|---|---|---|---|
| `ocelli-codec` | decode, video, mpeg2, all, folder viewer | This workspace's decoder registry. Its `video` module demuxes and parses parameter sets and slice headers, and hands H.264 and HEVC to WebCodecs. It holds the Rust MPEG-2 decoder SOURCE-POLICY permits | No |
| `oxideav-core` 0.1.35 | decode, all, folder viewer | "Core types and registries for oxideav". Its normal dependencies are `bytemuck`, `serde_json` and `thiserror`, and its source files are format, packet, frame and registry types with no codec module | No |
| `oxideav-mjpeg` 0.1.8 | decode, all, folder viewer | "Pure-Rust JPEG / Motion-JPEG codec", files under `src/jpeg/` | No, JPEG only |
| `ritk-codecs` 0.6.0 | decode, all, folder viewer | "JPEG, JPEG-LS, JPEG 2000, PackBits, RLE Lossless" | No |
| `openjph-core` 0.1.0 | decode, all, folder viewer | HTJ2K, JPEG 2000 Part 15 | No |
| `jpeg-decoder` 0.3.2 | decode, all, folder viewer | JPEG decoder | No |
| `jxl-*`, `jxl-oxide` | decode, all, folder viewer | JPEG XL decoder | No |
| `dicom-encoding`, `encoding*` | decode, video, mpeg2, all, folder viewer | DICOM encoding primitives and character set tables | No |
| `brotli-decompressor`, `flate2`, `miniz_oxide` | various | general compression | No |
| `web-sys` | every wasm graph | WebIDL bindings. The video build enables `VideoDecoder` and related bindings, which call the browser's decoder and contain none | No |

None of the crates or packages in these graphs is an H.264 or HEVC decoder. The video module and the mpeg2 module have the same 112 crates, which agrees with `docs/lld/build-targets.md:1021-1022` saying mpeg2-worker adds no dependency edge. The `oxideav` crates are reached through the image decode path and are not in the video or mpeg2 module.

**Conclusion.** No `cargo tree` graph over `ocelli-wasm` for `wasm32-unknown-unknown` (render, decode, video, mpeg2 and all features), over `ocelli-native` (default and shipped), or over the folder viewer, and no lock-resolved production `npm ls` over `@ocelli/core`, names a crate or package whose purpose is H.264 or HEVC decode.

**Where AC21's listing sits.** `grep -n 'AC21' docs/lld/build-targets.md` returns nothing. The F-241 record is the section `### F-241: the third module, and the measurement that took it` at `docs/lld/build-targets.md:1009`, and its by-symbol listing is the `twiggy top` table at lines 1127-1152, which ends right before `## The F-245 npm dev launcher` at line 1154. That section has no `cargo tree` listing of the single new edge that AC21 asks for. AC27's listing belongs after line 1152.

## Findings

- **F1, the library browser suite is red on the unmutated tip.** On the restored `842af6ce`, `npm run test:video:library` exits 1 with `FAIL D2 a refused replacement keeps the accepted source: the replacement refused: {"refusedAt":5,"refused":{"name":"VideoError","message":"MPEG-2 video is not decoded in this build, reopen the stream with the MPEG-2 module"},"samples":60,"stillShown":5}`. Every other row reads `ok`, AC11 and both AC26 rows included. The case at `packages/core/browser/video.mjs:3007-3034` expects the shell's `VideoControlRefused("mpeg2ModuleUrl")`. The source under test is loaded at `video.mjs:2583-2588` with no `mpeg2ModuleUrl`. Since `a34319a2` (S48, "close the whole-sprint review findings"), `packages/core/src/video.ts:3082-3093` leaves the module fact `"unknown"` for that load, and `video.ts:715-728` then posts and lets the worker refuse with code 3, as its comment says. The library and the browser case disagree, and the case was not updated with that change. The source does not show which of the two is intended.
- **F2, the AC7 fixture's doc comment overstates what it catches.** `crates/ocelli-pixel/tests/color.rs:1074-1076` says a second block beside this one exposes the 4:2:2 index, but the fixture has one block. It goes red under M2 only because the out-of-range read falls back to zero. AC18 still holds, because the named test goes red and AC8 catches the real next-block read.
- **F3, the brief names a `wasm-volume` case that `bin/ocelli.sh` does not have.** Nothing was run for it.
- **F4, AC21's `cargo tree` edge listing is missing from `docs/lld/build-targets.md`,** as described above.
- HEVC Main 10 is refused by name on this Chrome (`named-refusal, 0/60`), so the folder report has `frameCoverageComplete: false` on the restored tip. That is the host, not a mutation effect.
