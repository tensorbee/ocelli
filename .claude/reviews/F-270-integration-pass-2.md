# F-270 review, integration pass 2

**Reviewed**: commit `18fb215abe38cd1f9deb0c07a342caf50e145dc1` on `work/f-270-s49`, parent `b2a9a3e4` (the pass 1 merge). Worktree `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f270`, tracked tree clean, one untracked path `.claude/reviews/F-270-integration-pass-1.md`. `git write-tree` = `e586c108403f04566094669ada1af74a2edfb2dc`.
**Author / reviewer**: fix by the coordinator. Reviewer is an independent Claude subagent that authored neither the fix, the merge nor pass 1.
**Result**: 0 defects, 2 smells, 0 nitpicks

## Acceptance challenged

- Pass 1 D1 replayed: AC11 and the boundary line at `.claude/plans/F-270-design.md:439` and `:501` against the real graphs of all four wasm modules and `ocelli-native`.
- AC11's size figures, by building the decode module through the real `bin/ocelli.sh wasm-decode` and running the size gate it names.
- The rewritten JPEG XL paragraph at `docs/lld/codecs.md:880` to `:889`, every sentence, plus what the original said that the rewrite removed.
- Composition: whether the decode module's new third-party closure reaches the shipped licence files now that `@ocelli/wasm` stages that module.

## Evidence

All commands ran now in the worktree with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f270-review`. Logs and tree dumps are in this directory.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `git show 18fb215a` | fix commit | now | 2 files, the plan's AC11 and boundary line, and `docs/lld/codecs.md` section "The forward wasm cost" |
| `cargo tree -p ocelli-wasm -e normal --target wasm32-unknown-unknown --prefix none` (render, default) | e586c108 | now | exit 0. No `ritk-codecs`, `jxl-oxide`, `alloc-stdlib` or `ocelli-codec` line |
| same with `--no-default-features --features decode-worker` | e586c108 | now | exit 0. `alloc-stdlib v0.2.4`, `jxl-oxide v0.12.6`, `ocelli-codec v0.1.0`, `ritk-codecs v0.6.0 (vendor/ritk-codecs-0.6.0)` |
| same with `--no-default-features --features video-worker`, and with `mpeg2-worker`, the features `bin/ocelli.sh:853` and `:879` build | e586c108 | now | exit 0 each. `ocelli-codec` present, no `ritk-codecs`, `jxl-oxide` or `alloc-stdlib` |
| `cargo tree -p ocelli-native -e normal --prefix none`, default and `--all-features` | e586c108 | now | exit 0. None of the four names |
| `grep` of `DECODE_ALLOWED` in `scripts/decode_graph_check.py` | e586c108 | now | `alloc-stdlib` at :59, `jxl-oxide` at :70, `ritk-codecs` at :75. The set is enforced at :413 |
| `python3 scripts/decode_graph_check.py` | e586c108 | now | exit 0, `OK: decode build has no wgpu or naga, render build keeps wgpu, wasm-opt stays on` |
| `bin/ocelli.sh wasm-decode` | e586c108, wasm-pack 0.15.0, wasm-opt from Homebrew | now | exit 0. `pkg-decode/ocelli_wasm_bg.wasm` 2,415,061 bytes, equal to AC11's merge figure |
| `python3 scripts/pin_and_size_check.py --with-size`, only `pkg-decode` built | e586c108 | now | exit 1. `no .wasm found under crates/ocelli-wasm/pkg`, the remap probe and the two package licence lines all name the missing render `pkg` |
| `bin/ocelli.sh wasm`, then the same check | e586c108 | now | wasm exit 0, 2,216,647 bytes. Check exit 1: render 2,216,647 against baseline 2,207,285 and ceiling 2,317,649, decode 2,415,061 against baseline 2,410,896 and ceiling 2,531,440, then `no .wasm found` under `pkg-video` and `pkg-mpeg2` |
| `bin/ocelli.sh wasm-video`, `bin/ocelli.sh wasm-mpeg2`, then the same check | e586c108 | now | both exit 0. Check exit 0: path scan of four modules zero hits, video 3,087,206 against baseline 2,943,774 and ceiling 3,090,962, mpeg2 3,177,941 equal to its baseline, `OK: wasm-bindgen, wgpu pinned exactly, wasm size within budget, package licences match` |
| `python3 scripts/licence_check.py rust notices` | e586c108 | now | exit 0, `OK: licence check (rust, notices)` |
| `licence_check._rust_shipped()` names against the decode `cargo tree` names | e586c108 | now | 55 third-party decode-module packages absent from the shipped closure, including `alloc-stdlib`, `jxl-oxide`, `ritk-codecs`, `openjph-core`, `jpeg-decoder` and every `dicom-*` |
| `ls -a` of the registry copy of `alloc-stdlib-0.2.4`, its `Cargo.toml` licence key | registry cache | now | no LICENSE, LICENCE, COPYING or NOTICE file. `license = "BSD-3-Clause"` |
| `grep alloc-stdlib` over `ci`, `scripts`, `bin`, `docs/lld`, and `ls ci/notices/crates` | e586c108 | now | only `docs/lld/codecs.md:887` and the decode graph pin. `ci/notices/crates` holds 17 rows, none for `alloc-stdlib` |
| `python3 scripts/prose_check.py` | e586c108 | now | exit 0, 1999 files clean. The fix's added lines carry no semicolon and no em-dash |

## Pass 1 disposition

- **D1, closed.** AC11 at `.claude/plans/F-270-design.md:439` and the boundary line at `:501` now say the render module and `ocelli-native` do not reach `ritk-codecs` and the decode module does through F-202's `decode-worker`. Both are true by the trees above. The byte figures 2,410,896 (equal to `ci/wasm-decode-size.json`) and 2,415,061 hold, the second reproduced now through the real `bin/ocelli.sh wasm-decode` on a tree whose code is the merge's, since the fix touches only prose. The delta 4,165 is 0.17 percent, inside the 5 percent tolerance. "F-239 AC29 predates" F-202 holds: F-239 is S46 and the edge landed in `11ff810a`, S48.
- **External LLD paragraph**, rewritten by the fix. Its sentences are true, see Verified clean. What it dropped is S1.

## Defects

None.

## Smells

### S1, the rewrite deletes the only record of the alloc-stdlib licence obligation on the day its condition came true

**Where**: `docs/lld/codecs.md:885` to `:889`, replacing the original sentence "If that link happens, `alloc-stdlib` enters the closure and ships no licence file, so F-220's generator would need a pinned text in `ci/notices/sources.toml`".
**What**: the original was a conditional obligation. The link has happened, so the obligation is now live, and nothing discharged it (no `ci/notices/crates` row, no `sources.toml` pin, no mention in `scripts/licence_check.py`). The rewrite states that the link happened and that `alloc-stdlib` is in `decode_graph_check.py`'s pinned set, which is a dependency allow-list and says nothing about licence text. A reader now sees `alloc-stdlib` named, pinned and apparently accounted for.
**Why it is wrong**: microscope section 3 asks remediation to delete wrong sentences, and this one was not wrong. Its premise became true. The sentence is still needed because the obligation is open, and `licence_check.py` passes without it (E1), so no gate re-raises it once the prose is gone.
**Trigger**: `git grep -n alloc-stdlib -- ci scripts docs` on `18fb215a` names only `docs/lld/codecs.md:887` and `scripts/decode_graph_check.py:59`.
**Expected**: the paragraph keeps the obligation as a present-tense fact, for example that `alloc-stdlib` ships no licence file and has no pinned text yet, with its owner. **Actual**: the obligation is gone.
**Scope and regression**: present on HEAD, introduced by `18fb215a`. Smallest fix is one restored sentence in present tense pointing at E1's owner. No code change.

### S2, AC11's named re-check exits 1 when followed as written

**Where**: `.claude/plans/F-270-design.md:439`, "`bin/ocelli.sh wasm-decode` and `pin_and_size_check.py --with-size` re-check it on the integrated tree".
**What**: `--with-size` checks all four modules and refuses when any `pkg*` directory is missing. Running exactly the two named commands on a fresh tree exits 1 with `no .wasm found under crates/ocelli-wasm/pkg`. It reaches exit 0 only after `bin/ocelli.sh wasm`, `wasm-video` and `wasm-mpeg2` have also run.
**Why it is wrong**: an AC's verification instruction that goes red for an unrelated reason when followed is the false-claim class in microscope section 3, softened here to a smell because the decode line does print within its ceiling before the failure. The mechanism is the end-of-sprint batch, or a reader, taking a red that has nothing to do with F-270 or concluding the decode figure was never checked.
**Trigger**: on a tree with only `pkg-decode` built, `python3 scripts/pin_and_size_check.py --with-size`. **Expected**: the named procedure re-checks the decode module and exits 0 on a good tree. **Actual**: exit 1.
**Scope and regression**: plan prose only. Smallest fix is to name `bin/ocelli.sh gate wasm`, which at `bin/ocelli.sh:447` to `:451` runs `decode_graph_check.py` and builds all four modules before the size check, or to name all four builds.

## Nitpicks

None.

## External, not counted against F-270

### E1, the shipped decode module's third-party closure is missing from THIRD_PARTY_LICENSES

**Classification**: defect against the tree, high severity (licence attribution in a published package). Predates F-270. It arrived with F-202's `decode-worker` widening in S48 (`11ff810a`, measured 2026-11-20 in `decode_graph_check.py`'s comment), because F-220's closure walk was written when the decode module linked no codec.
**Where**: `scripts/licence_check.py:1292` to `:1314`. `_rust_shipped` walks `ocelli-wasm` with `cargo metadata --filter-platform wasm32-unknown-unknown` at default features, which is the render module only, plus `ocelli-native`. `render_closure` at `:2371` generates `THIRD_PARTY_LICENSES` from that walk.
**Consumers**: `packages/wasm/scripts/stage.mjs:33` to `:62` builds `wasm-decode` and copies it into `dist/decode`, exported as `@ocelli/wasm/decode`, and copies the root `THIRD_PARTY_LICENSES` beside it. `scripts/release_wasm.py:190` names the same module.
**Trigger**: compare `licence_check._rust_shipped()` names with the decode-worker `cargo tree`. **Expected**: every third-party package linked into a shipped module appears in the closure the notices are generated from. **Actual**: 55 are absent, among them `alloc-stdlib` (BSD-3-Clause, no licence file in the package, no `ci/notices` pin), `alloc-no-stdlib`, `brotli-decompressor`, the thirteen `jxl-*` crates, `jpeg-decoder`, `openjph-core`, `oxideav-*`, `snafu`, `tracing*` and every `dicom-*` crate. `licence_check.py rust notices` exits 0 regardless. `cargo deny` runs with `all-features = true` and checks expressions, not attribution, so it does not catch this. `ritk-codecs` and `openjph-core` do carry hand-checked bodies in `THIRD_PARTY_NOTICES`, so F-270's own crate is attributed.
**Smallest regression**: add the decode-worker resolve (`--no-default-features --features decode-worker` on wasm32) to `_rust_shipped`'s queries and regenerate, which will then require the `alloc-stdlib` pin the original LLD sentence predicted. A guard test that asserts the closure contains a decode-only package such as `jxl-oxide` would go red today. Owner is the coordinator, against F-202 or a new F-ID.

### Observation, video module headroom

The video module measured 3,087,206 bytes against a ceiling of 3,090,962, 4.87 percent above its baseline with 3,756 bytes left. It has no `ritk-codecs` edge, so F-270 cannot move it. Noted for the end-of-sprint measurement batch. The render module measured 2,216,647, 0.42 percent above its baseline, also without a codec edge.

## Verified clean

- Every factual sentence the fix adds to AC11, the boundary line and the LLD paragraph, executed above: render and `ocelli-native` reach none of `ocelli-codec`, `ritk-codecs`, `jxl-oxide` or `alloc-stdlib`, the decode module carries all four, each of the three named crates is in `DECODE_ALLOWED` and that set is enforced, the byte figures and the tolerance claim hold, and `remote.rs:1660` registers the JPEG 2000 decoders so the patch does ship in the decode module.
- The LLD's 940,335 and 75 byte figures are historical and unchanged by the fix.
- The fix's wording is true for the video and mpeg2 modules too, which reach `ocelli-codec` without any of the three named crates, and the paragraph's "the render module and `ocelli-native` still do not reach `ocelli-codec`" is true as scoped.
- `decode_graph_check.py`, `prose_check.py` and `licence_check.py rust notices` exit 0.

## Limitations and handoff

- Not run: `bin/ocelli.sh gate wasm`'s clippy arms, the npm pack of `@ocelli/wasm`, `licence_check.py binaries`, any browser path, and AC12's bench. The four `pkg*` directories now exist in the worktree, gitignored, written by this pass.
- E1 is not F-270's to fix, but S1 should name it so the obligation survives.
- Next owner: implementation addresses S1 and S2 in prose, then a fresh independent pass.
