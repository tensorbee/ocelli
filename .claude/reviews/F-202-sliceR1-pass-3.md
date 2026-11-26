# F-202 slice R1, review pass 3

Reviewed commit `3fd13011` in the detached checkout `ocelli-wt/f202-rev`.
In scope: the answers to pass 2 (D1, S1, S2, N1 to N3), the licence tool's
new render walk, the regenerated THIRD_PARTY_LICENSES, and the plan edit at
`.claude/plans/F-202-design.md:1222` to `:1240` with the new AC36 row. The
coordinator's rulings are the standard. For S1, the render half becomes a
`cargo tree` walk of the render module's own feature set and target, the way
`DECODE_TREE_COMMAND` works, and the file is regenerated. For S2, the page
half belongs to the F-202 browser slice, and the plan states today's
behaviour and names a row.

## Defects

None.

## Smells

**S1. Nothing binds the render walk to the render build, though the decode walk has exactly that test.**
`scripts/licence_check.py:1303` to `:1307` (`RENDER_TREE_COMMAND`), and
`scripts/tests/test_licence_check.py:900` to `:931`
(`test_the_decode_walk_uses_the_shipped_build_command`).

The ruling says the render half walks "as DECODE_TREE_COMMAND is". The
decode half has two guards:
- the count literal,
- a test that parses the `wasm-decode` arm of `bin/ocelli.sh` and compares
  its cargo flags with the walk's, so "a feature or a target the shipped
  build gains that the walk does not resolve goes red here".

The render half has only the count literal. The literal catches an edit to
`RENDER_TREE_COMMAND` itself. Each of these went red on `test_closure_lists_each_shipped_crate_once`:
- dropping `--target` gives 166,
- `-e normal` gives 158,
- adding `--no-default-features` gives 156.

It cannot catch drift on the build side. I added `--features video-worker`
to the `wasm` arm's cargo tail (`bin/ocelli.sh:811` to `:812`), and all 104
licence tests stayed green. With that particular feature the closure happens
to lose only `ocelli-geom`, which is a workspace member, so no notice is
missed. But the guard is absent for any feature. That direction is the
dangerous one: the notice file would under-list crates that ship.

**Fix.** Give the render walk the decode test's twin. Parse `_case_arm(shell,
"wasm")` and assert its cargo tail has:
- no `--features`, `-F` or `--all-features`,
- no `--no-default-features`,
- a target that is the wasm32 default.

Then assert the same of `RENDER_TREE_COMMAND`, with its `-e` equal to
`NATIVE_TREE_COMMAND`'s.

**S2. The plan's "what the code does today" sentence quotes a page sentence the page does not produce.**
`.claude/plans/F-202-design.md:1228` to `:1232`.

The plan says that on a `window_source` 2 record "the page shows its
existing refusal sentence, `The remote frame was refused: attribute.`". No
tracked page code contains that sentence. It is the plan's designed status
line (`F-202-design.md:1429`, `The remote frame was refused: {code}.`),
which has not been built.

Today's path is this:
1. `parseFactsRecord` throws `attribute` (`decode-worker.js:561`).
2. `replyRefusal` posts `{ kind: "status", ok: false, code: "attribute" }`
   (`decode-worker.js:640`).
3. The page routes it through `pair.odd` to `remoteDecodeRefusal`
   (`page.html:4095`).
4. That writes `The remote frame could not be decoded. Code attribute.`
   (`page.html:3030`). `page-remote.test.ts:924` asserts the same shape for
   `wrong-uid`.

The rest of the paragraph is true:
- the two cited lines are the two validations,
- nothing is published, because the throw comes before either `postPort`,
- the sentence is the same one the pre-record `decode_staged` refusal
  produced.

Pass 2 made the same error ("the page still shows the same 'The remote
frame was refused: attribute.'"), and this edit copied it. The ruling asks
the plan to state today's behaviour truthfully, so this is the one sentence
that has to be right.

**Fix.** Quote `The remote frame could not be decoded. Code attribute.` and
cite `page.html:3030`. AC36's target sentence `The remote frame was refused:
window.` is consistent with the designed status list, so it can stay. Add
one clause to the row saying that the browser slice either builds that
status line or asserts `... could not be decoded. Code window.` in its
place, so the row's red condition matches what the page writes.

## Nitpicks

**N1. A ragged reflow in the plan paragraph.**
`.claude/plans/F-202-design.md:1236` to `:1238`.
"Because the" / "record is written per" / "decode, per-frame windows ..."
are left as three short lines. Rewrap the paragraph.

**N2. The renamed test's comment hands the CpuRaster draw to "the integrated browser row" without naming it, and AC28 has no browser half.**
`examples/folder-viewer/tests/remote_route.rs:308` to `:311`.
AC28's sequencing cell is `Implementation` alone, not "then integrated
browser". AC36 is the row that draws the padding-unreadable instance under a
request window in the browser. Name AC36 in the comment.

AC28's own text still asks for the decode route's samples "committed
through a host-side render session and drawn by the same `CpuRaster`". No
test in `remote_route.rs` does that, and this commit does not change it.
That is the coordinator's call, either for the AC28 wording or for a later
slice.

**N3. The shared walk's error no longer names its module.**
`scripts/licence_check.py:1336` to `:1338`.
`_wasm_shipped` takes `label` ("ocelli-wasm render" or "ocelli-wasm
decode"), but the `ShippedClosureError` text says only "the shipped wasm
module's graph". Before this commit it said "the decode module's". Put the
label in the message.

## Pass 2 findings

| Finding | State | Evidence |
|---|---|---|
| D1, folder-viewer clippy red | Closed | The unused `PreviewError` import is gone, and the three reads are `.first()` and `.get(n)`. `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` exits 0. `rustfmt --check --edition 2024` is clean on both changed `.rs` files. |
| S1, render closure from the unified metadata resolve | Closed, with the binding test gap as S1 above | Details below. |
| S2, page half of `window_source` 2 owned by no row | Closed for ownership, with the today sentence as S2 above | AC36 names the two validations, which are `decode-worker.js:561` and `render-worker.js:1110` (both line numbers verified), the request-window draw, the no-window `window` refusal and its sentence, and the two validation tests. It is marked Integrated browser. `decode-worker.test.ts:703` currently lists `{ windowSource: 2 }` among the broken records, and AC36 implies that test flips. |
| N1, LINEAR parenthesis | Closed | The comment now reads `((x - (c - 0.5 - (w - 1) / 2)) / (w - 1)) * 255`. |
| N2, the staging comment | Closed | `remote.rs:1420` to `:1422` takes the suggested wording. |
| N3, the test name | Closed, comment wording in N2 above | The test is renamed to `a_request_window_windows_the_transferred_samples_to_the_local_route_s_bytes` and says the CpuRaster draw is not run. |

### S1 in detail

**What the render module builds.** The `wasm` arm (`bin/ocelli.sh:802` to
`:813`) runs `wasm-pack build crates/ocelli-wasm --target web --out-dir pkg
-- --config "$WASM_REMAP"`. There is no feature flag, so the feature set is
`default = ["render-worker"]`, and the target is wasm-pack's default,
wasm32-unknown-unknown. `RENDER_TREE_COMMAND` is `cargo tree --locked
--offline -p ocelli-wasm -e normal,build --prefix none --format {p} --target
wasm32-unknown-unknown`. That is the same feature set and target.

**The walk equals the graph.** I compared each walk with an independent
`cargo tree` run, after stripping the ` (*)`, ` (proc-macro)` and path
suffixes. Each set matches exactly:

| Module | Independent tree | Tool walk | Equal |
|---|---|---|---|
| render (default) | 81 | 81 (`_wasm_shipped(RENDER_TREE_COMMAND)`) | yes |
| decode (`--no-default-features --features decode-worker`) | 98 | 98 (`_wasm_shipped(DECODE_TREE_COMMAND)`) | yes |
| video (`video-worker`) | 117 | not walked, stage.mjs does not ship it | the closure lacks only `ocelli-geom v0.1.0`, a workspace member |
| mpeg2 (`mpeg2-worker`) | 117 | not walked | same, only `ocelli-geom` |

flate2 1.1.10 and miniz_oxide 0.9.1 appear only in the decode, video and
mpeg2 graphs. zlib-rs and termcolor appear in none of the four graphs. The
native walk does not contain them either.

**THIRD_PARTY_LICENSES.** The diff is 37 deletions and 0 additions:
- the `termcolor 1.4.1` row and its three `carrier:` lines. The three shared
  texts stay, carried by byteorder and memchr.
- the `zlib-rs 0.6.7` row and its own licence text block.

Nothing a shipped module links was removed. Every remaining crate is still
in the closure, which `test_tracked_file_matches_regeneration` and
`licence_check.py binaries` both confirm.

**The count.** `L._rust_shipped()` computes 159 third-party records, and
that matches the literal.

**The new unit test goes red under the old walk.** I put back the old
`_walk_closure` from `3fd13011^` and replaced the render line with
`_walk_closure(_cargo_metadata(["--filter-platform",
"wasm32-unknown-unknown"]), "ocelli-wasm")`. Four tests went red:
- `test_a_metadata_only_crate_stays_out_of_the_render_closure`, with
  `'planted-crate' unexpectedly found`,
- `test_closure_lists_each_shipped_crate_once`, with `161 != 159`,
- `test_the_binaries_gate_does_not_fetch`,
- `test_tracked_file_matches_regeneration`.

So the old method gave 161, as pass 2 found, and the fixture detects it
without depending on the host graph.

## Mutations

Each was applied, run and restored with `git checkout`.

| # | Mutation | Result |
|---|---|---|
| R1 | The render half back to the metadata `_walk_closure` | Red: 4, the new fixture included |
| R2 | `--target` dropped from `RENDER_TREE_COMMAND` | Red: 4, `166 != 159`, the objc2 test too |
| R3 | `-e normal` in `RENDER_TREE_COMMAND` | Red: 3, `158 != 159` |
| R4 | `--no-default-features` added to `RENDER_TREE_COMMAND` | Red: 3, `156 != 159` |
| R5 | `--features video-worker` added to the `wasm` arm of `bin/ocelli.sh` | Green, all 104. This is S1 |

## Commands

Green:
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`
- `cargo test -p ocelli-folder-viewer --test remote_route` (3)
- `cargo test -p ocelli-wasm --no-default-features --features decode-worker`
  (20, 0, 18, 2, 8, 0)
- `python3 -B -m unittest discover -s scripts/tests -p test_licence_check.py` (104)
- `python3 scripts/licence_check.py binaries`
- `bin/ocelli.sh gate licences`, `gate guards`, `gate docs`
- `python3 scripts/prose_check.py` (2009 files clean)
- `rustfmt --check --edition 2024` on `remote_route.rs` and `remote.rs`

I removed `target-f202rev`. The checkout is clean apart from this report
and the ignored scratch extract.

F-202 slice R1, pass 3: 0 defects, 2 smells, 3 nitpicks.

**Verdict: not clean, another pass is needed.** D1 is closed, and folder-viewer
clippy is green. The render walk now equals what the render module builds, and
the decode walk still matches the decode build. The licence file lost
exactly the two crates no shipped module compiles, the count 159 is what the
tool computes, and the new fixture goes red under the old metadata walk. Two
smells remain. First, the render walk has no test binding it to the `wasm`
build arm, so a feature the render build gains would leave the notice file
short with every test green. Second, the plan's "today" paragraph quotes a
page sentence the page does not write. Today's sentence is `The remote frame
could not be decoded. Code attribute.`
