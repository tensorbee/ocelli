# F-202 slice R1, review pass 2

Reviewed commit `737ab189` in the detached checkout `ocelli-wt/f202-rev`.
In scope: the answers to pass 1 (S1 to S3, N1 to N3), the three carried
nitpicks (slice S pass 2 N2 and N4, slice L pass 6 N1), the
THIRD_PARTY_LICENSES zlib-rs row, and the plan edit at
`.claude/plans/F-202-design.md:1202` to `:1230`. I read the acceptance
extract `.claude/scratch/F-202-sliceR.md` in full. The coordinator's S1
ruling is the standard: an unreadable padding attribute refuses only the
image's own automatic window, the record carries that refusal, the samples
still transfer, and a series or request window still draws.

## Defects

**D1. `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` is red, and so is the floor `clippy` gate.**
`examples/folder-viewer/tests/remote_route.rs:9` and `:354` to `:356`.
The failing lines are all new in this commit. There are four errors:

- `PreviewError` is imported and never used (`unused_imports`).
- `drawn[0]`, `drawn[64]` and `drawn[149]` each fail `clippy::indexing_slicing`.

`bin/ocelli.sh` line 59 lists `cargo clippy --workspace --all-targets -- -D
warnings` as the floor `clippy` gate, so this tree cannot pass `gate
--floor`. Pass 1 ran the same folder-viewer line and it was green at
`1f68e6b9`. `cargo test` still compiles these lines, because the test
profile warns where clippy denies.

**Fix.** Drop the unused import. Read the three bytes with `.get(n)`, the
shape used elsewhere in the file, for example
`assert_eq!(drawn.get(64), Some(&129), ...)`.

## Smells

**S1. The zlib-rs row is a closure-tool artefact, not a shipped crate. The new test comment states the opposite.**
`THIRD_PARTY_LICENSES` (the new zlib-rs 0.6.7 row and its licence text),
`scripts/tests/test_licence_check.py:848` to `:853`, and
`scripts/licence_check.py:1361` to `:1389`.

No shipped wasm module links zlib-rs, and none did before this commit. The
evidence follows.

- **Shipped graphs are unchanged.** I ran `cargo tree --locked --offline -p
  ocelli-wasm --target wasm32-unknown-unknown -e normal,build` for each
  shipped feature set, at `8495396a` (a detached `f202-base` checkout, since
  removed) and at `737ab189`.

  | Feature set | Crates at 8495396a | Crates at 737ab189 | Diff | zlib-rs |
  |---|---|---|---|---|
  | default (render) | 81 | 81 | none | absent |
  | decode-worker | 98 | 98 | none | absent |
  | video-worker | 117 | 117 | none | absent |
  | mpeg2-worker | 117 | 117 | none | absent |

  The three worker graphs do reach flate2 1.1.10 through
  `dicom-transfer-syntax-registry`. The render graph does not reach flate2
  at all.
- **zlib-rs is never compiled.** For each of the four feature sets I ran
  `cargo check --target wasm32-unknown-unknown --message-format=json` and
  read the `compiler-artifact` package ids:
  - render: 74 units, with no flate2, miniz_oxide or zlib-rs
  - decode: 93 units, video and mpeg2: 107 units each. All three compile
    `flate2@1.1.10` and `miniz_oxide@0.9.1` and never `zlib-rs`.

  The workspace pins flate2 with `default-features = false, features =
  ["rust_backend"]` (`Cargo.toml:121`), so miniz_oxide is the backend.
  flate2's `zlib-rs` feature is never turned on. The metadata resolve's
  flate2 node lists `any_impl, default, miniz_oxide, runtime_detection,
  rust_backend`, and `zlib-rs` is not among them.
- **The tool counts it anyway.** The render half of `_rust_shipped` is
  `cargo metadata --filter-platform wasm32-unknown-unknown` followed by
  `_walk_closure` from `ocelli-wasm`. Two artefacts of `cargo metadata`
  combine here:
  1. **Feature unification.** The metadata resolve unifies features across
     every workspace member and every dependency kind. `1f68e6b9`'s
     folder-viewer dev-dependency on `ocelli-wasm` with `decode-worker`
     turns that feature on for ocelli-wasm's metadata node. Its features read
     `['default', 'render-worker']` at `8495396a` and `['decode-worker',
     'default', 'render-worker']` at `737ab189`. As a result, the
     "render" walk grows from 84 packages to 142 and now reaches
     `ocelli-dicom`, `dicom-transfer-syntax-registry` and flate2.
  2. **A weak optional dependency.** flate2's resolve node lists `zlib_rs`
     as a dependency even though the `zlib-rs` feature is off. Its only
     reference is the weak feature `runtime_detection = ["zlib-rs?/std"]`.
     `cargo tree` correctly leaves it out.

  `_decode_shipped` and `_native_shipped` both report no zlib-rs. The only
  difference between the closures at the two commits is the single line
  `zlib-rs 0.6.7`, 160 against 161.
- **The same method already overstated before this commit.** The render
  half rebuilt as a `cargo tree` walk (default features, wasm32, normal and
  build edges), together with the unchanged decode and native halves, gives
  159. The difference from `8495396a`'s 160 is `termcolor 1.4.1`, which is
  in no shipped graph and is not compiled into the render module (0
  artefacts). So THIRD_PARTY_LICENSES already carried one unused row through
  the same unification route.

**What is false.** The new test comment says "the render wasm graph reaches
flate2 1.1.10 through dicom-transfer-syntax-registry's normal edge, and
flate2 1.1.10 pulls zlib-rs 0.6.7". The render graph reaches neither, and
no graph compiles zlib-rs. The comment also says the recorded file "lacked
the zlib-rs row". The progress note calls this "pre-existing drift the
licence gate exposed". Both claims are false. At `8495396a` the computed
closure was 160 and matched the recorded file. The drift was introduced by
`1f68e6b9`'s dev-dependency through the tool's metadata walk, not by any
change to a shipped artefact.

**Consequence.** The closure now overstates, so the licence file is
over-inclusive and no shipped module grew. A legal notice for an unshipped
crate is harmless. The tool's defect is the real problem: from now on, any
dev-dependency feature in any workspace member grows the "render" closure.
`_rust_exception_problems` would then wrongly refuse an exception row for a
crate that does not ship. The literal 161 pins that artefact.

**Fix.** Make the render half a `cargo tree` walk, the shape
`DECODE_TREE_COMMAND` already uses: `cargo tree --locked --offline -p
ocelli-wasm -e normal,build --prefix none --format {p} --target
wasm32-unknown-unknown`, at default features. Then drop the zlib-rs row,
and the termcolor row the same walk also drops. Set the count literal to
the newly computed figure (159 on this tree), and correct the test comment.
If the coordinator would rather not touch the tool inside F-202, the
minimum is to correct the comment and the progress note: say the row comes
from the metadata walk's feature unification with the new dev-dependency,
not from a shipped edge, and file the tool fix as its own row.

**S2. The page half of the S1 ruling has no acceptance row, so nothing makes sure it gets built.**
`.claude/plans/F-202-design.md:1224` to `:1229`, and
`examples/folder-viewer/src/decode-worker.js:561`
(`windowSource > 1`). See also `render-worker.js:1110`.

The record half of the ruling is done and proven. The page half is not:

- **No wrong pixel today.** `parseFactsRecord` throws `attribute` on
  `window_source` 2 and publishes nothing.
  `decode-worker.test.ts:703` asserts that, and that the worker stays usable.
- **No new false sentence.** Before this commit `decode_staged` refused the
  same instance with `Attribute`, so the page still shows the same "The
  remote frame was refused: attribute." The code name is less precise than
  the local route's `window`, but that is not new.

The gap is ownership. The plan's text says "the page applies a series or
request window to them as the local route allows". No AC row, browser case
or status sentence names `window_source` 2. The status list at
`.claude/plans/F-202-design.md:1418` to `:1424` covers source 1 only. AC16,
AC19, AC21 and AC28 are all "Implementation, then integrated browser", so
deferring the browser half fits the plan's sequencing. But the only record
of this behaviour is in the ignored scratch extract. The extract itself
calls the no-window page path "undecided product behaviour".

**Failure scenario.** The browser step lands every named row green. The
page still refuses `window_source` 2 as `attribute`, so a series window can
never draw an unreadable-padding instance on the remote route. The local
route can draw it. No row goes red.

**Fix.** Add one row to the plan, beside the padding row. It names:
- the page behaviour for `window_source` 2 with a series or request window
  (draws),
- the behaviour without one (refused `window` by name, matching the local
  route),
- the status sentence,
- the two worker validations that must admit the code.

Mark it "integrated browser". It can then be a later slice's work, as the
implementer intends.

## Nitpicks

**N1. The LINEAR formula in the request-window test comment has a misplaced parenthesis.**
`examples/folder-viewer/tests/remote_route.rs:307` to `:308`.
The comment reads "y = (x - (c - 0.5 - (w - 1) / 2) / (w - 1)) * 255". As
written, that parses as `(x - lower / (w - 1)) * 255`, which gives
64 x 255 at stored 64. The intended form is
`((x - (c - 0.5 - (w - 1) / 2)) / (w - 1)) * 255`. That is C.11.2.1.2's
`((x - (c - 0.5)) / (w - 1) + 0.5) * 255` rearranged.

The three asserted bytes are right. At c 64 and w 128 the lower bound is 0
and the upper bound 127, which gives:
- stored 0 draws 0,
- stored 64 draws 64 / 127 x 255 = 128.5039, which rounds to 129,
- stored 149 draws 255.

**N2. The staging comment still says the padding refusal "blocks only the decode that needs it".**
`crates/ocelli-wasm/src/remote.rs:1416` to `:1421`.
After this commit the refusal blocks no decode. It becomes the record's
`window_source` 2. The `Staged::padding` field doc was updated, but this
comment was missed. Suggested wording: "so the refusal reaches only the
automatic window, as the record's refused source, and a stored window still
applies".

**N3. The request-window test's name claims more than it checks.**
`examples/folder-viewer/tests/remote_route.rs:312`,
`a_request_window_draws_the_same_bytes_on_both_routes_when_the_padding_is_unreadable`.
The remote half is the test's own reconstruction, `VoiTransform::apply`
followed by `display_index(_, 255)`, applied to the transferred samples. It
does not run the route's draw. AC28 asks for the decode route's samples to
be "committed through a host-side render session and drawn by the same
`CpuRaster`", and on the LINEAR path that draw reads the 1024-wide ramp.
The test proves the samples and the record, which is what this slice can
prove. Either rename it ("windows the transferred samples to the local
route's bytes") or say in the comment that the CpuRaster draw is the
browser row's job.

## Pass 1 findings and carried nitpicks

| Finding | State | Evidence |
|---|---|---|
| S1, the padding refusal fails the whole decode | Closed for the record and native route, the page half is S2 above | `remote.rs:1141` to `:1160` maps a padding or pool refusal to `(0.0, 0.0, WINDOW_FN_LINEAR, REFUSED_AUTO_WINDOW_SOURCE, AUTO_WINDOW_INDEX)`. That matches `file_window_of` (`preview.rs:1665` to `:1669`), where the same two refusals become `PreviewError::Window` in `held.auto` only. The cross-route test confirms that the local route refuses `window` and the remote record carries 2 with all 150 samples. M1 and M2 are red. |
| S2, the refusal branches are untested | Closed | Four new fixtures in `remote_independent.rs`: a limit without a value, a misordered range, 32 stored bits, and 32 stored bits with a stored window. M3, the pass 1 mutation, is now red. M4 is red too. |
| S3, the wrong decoy width | Closed | Both comments now read low rank 2, high rank 148, centre 74.9998779296875 and width 145.999755859375, which are pass 1's computed values. |
| N1, six against twelve entries | Closed | `remote_independent.rs:1316` says twelve. |
| N2, OB Palette LUT Data | Closed | The elements are now OW, with the same one-byte-per-entry packing and a comment citing C.7.6.3.1.5. AC21 is still green. |
| N3, the quantizer copy | Closed | The AC19 comment says why `display_index` is not called and that the browser read covers it. |
| S pass 2 N2, a decode fragment not specific to decode | Closed | The new fragment `byte baseline). Either reduce it or re-baseline the decode module` matches only `pin_and_size_check.py:645` to `:646`. Render says "re-baseline with --accept-size", video and mpeg2 name their own module, and the gzip refusal says "byte recorded figure)". P1 is red. The runbook row 102 was regenerated. |
| S pass 2 N4, the boundary search with the gate's own expression | Closed | Literals 898 and 897: `int(898 * 1.05) = 942` and `int(897 * 1.05) = 941`, against the measured 942. A host whose zlib differs now gets a plain `fail` and no `StopIteration`. G1 to G3 are red. |
| L pass 6 N1, the verify-upstream test reads the host registry | Closed | `plant_dicom_core_registry` patches `_registry_roots` in both binding tests. With K11 applied and `CARGO_HOME` pointing at an empty scratch folder, both go red. Restored, both are green under the same empty `CARGO_HOME`. |

## Plan edit, lines 1202 to 1230

The record row is true of the code:
- `window_source` 2 is `REFUSED_AUTO_WINDOW_SOURCE`.
- The record carries centre 0, width 0, `window_fn` 0 and `window_index`
  `0xffff_ffff`, which is the colour row's no-window shape.
- The two triggers it names are the two the code has: padding unreadable,
  and the pool refusing.

The prose sentence "the page applies a series or request window to them"
describes the intended behaviour, not the code. Both workers refuse the
code today. That is acceptable in a design plan only if a row owns the
page half, so see S2. The row's "0xffff_ffff when automatic" also covers
the refused case, though it does not say so.

## Mutations

Each was applied, run and restored with `git checkout`.

| # | Mutation | Result |
|---|---|---|
| M1 | The padding or pool refusal returns `Err(RemoteError::Attribute)` from `decode_staged` again | Red: 3 in `remote_independent` (limit without value, misordered, 32-bit) and 2 in `remote_route` |
| M2 | The record's source emitted as `1_u32` in place of `REFUSED_AUTO_WINDOW_SOURCE` | Red: the same 3 and 2 |
| M3 | `bits_stored > EXACT_STORED_BITS` loosened to `> 64` (`remote.rs:1430`) | Red: `a_padding_range_above_the_stored_bit_bound_refuses_only_the_automatic_window` |
| M4 | The explicit-window branch raises the carried padding refusal | Red: `a_stored_window_still_applies_when_the_padding_is_refused` |
| P1 | The decode raw refusal names "the render module" | Red: `guard_probe.py --only pins.decode-size-ceiling` reports HARNESS, not at the declared refusal |
| G1 | gzip `>=` for `>` | Red: `test_gate_passes_gzip_exactly_at_its_ceiling` |
| G2 | gzip ceiling `1 + 2 * tolerance` | Red: `test_gate_refuses_gzip_one_byte_over_its_ceiling` |
| G3 | gzip ceiling `+ 1` | Red: `test_gate_refuses_gzip_one_byte_over_its_ceiling` |
| K11 | The name and version binding in `_registry_package` removed, `CARGO_HOME` empty | Red: both binding tests, one failure each |

## Commands

Green:
- `cargo test -p ocelli-wasm --no-default-features --features decode-worker`
  (20, 0, 18, 2, 8, 0)
- `cargo test -p ocelli-folder-viewer --test remote_route` (3)
- `cargo clippy -p ocelli-wasm --no-default-features --features decode-worker --all-targets -- -D warnings`
- `cargo check -p ocelli-wasm --target wasm32-unknown-unknown --no-default-features --features decode-worker`
- `rustfmt --check --edition 2024` on the three changed `.rs` files
- `python3 -m unittest scripts/tests/test_pin_and_size_check.py` (89)
- `python3 -B -m unittest discover -s scripts/tests -p test_licence_check.py` (103)
- `bin/ocelli.sh gate licences`, `gate guards`, `gate docs`
- `python3 scripts/prose_check.py` (2008 files clean)

Red:
- `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`, 4
  errors, D1

I did not build the render module with wasm-pack. The render module's
dependency graph is identical at both commits, and its compiled unit set
contains no zlib-rs, so a size measurement could not move for this reason.
I removed `ocelli-wt/f202-base` and `target-f202rev`. The checkout is clean
apart from this report and the ignored scratch extract.

F-202 slice R1, pass 2: 1 defects, 2 smells, 3 nitpicks.

**Verdict: not clean, another pass is needed.** All of pass 1 and the three
carried nitpicks are closed, each with a test that goes red under its
mutation. The S1 ruling holds at the record level and matches the local
route. The new test file fails folder-viewer clippy, and so the floor
clippy gate. The zlib-rs row comes from the licence tool's metadata walk
picking up the new dev-dependency's features, not from anything shipped,
and the comment beside it says otherwise. The page half of the ruling has
no row that owns it.
