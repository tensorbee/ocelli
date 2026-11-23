# F-274 and F-279 composition, independent review, pass 1

**Reviewer**: Claude (Fable 5.1), independent, read-only, git plumbing against
the canonical object database only. No build, no cargo, no node, no browser.
**Subject**: the three-way composition of two reconstructed single-story deltas
onto the sprint composition, not the stories' own content.

Trees reviewed:

| Role | Tree |
|------|------|
| Composition before | `d049afce` |
| F-274 base / final | `e07b6640` / `ff096c45` |
| After F-274 | `4e3edbad` |
| F-279 base / final | `bca5956a` / `17244869` |
| After F-279, current composition | `045f6af1` |

## 1. Accounting

Method: for every path in `diff-tree base final` on each side, compare the
result blob to base, ours and theirs. For content merges, compare the sorted
set of `+`/`-` lines of `diff base final` against the sorted set of `diff ours
result`, so a dropped or doubled hunk shows as an asymmetric difference.

**F-274 onto d049 (19 paths changed by theirs, 73 changed by ours).**
Eleven paths equal theirs' blob with ours untouched or already identical.
Six are content merges (README.md, bin/ocelli.sh, page.html, preview.rs,
tests/preview.rs, auto.mjs). No path changed only in ours reverted to base.
No path changed in theirs is missing from the result. Two apparent oddities
resolve cleanly:

- `crates/ocelli-dicom/src/lib.rs` result equals ours (`348bfe6f`), not
  theirs. d049 already carried `mod frame_presentation;` and the
  `pub use frame_presentation::{...}` block, and `frame_presentation.rs` plus
  its two test files are already identical blobs in d049. `diff ff096 4e3e`
  for lib.rs adds only composition content (display_aspect, waveform). Nothing
  lost.
- `preview.rs` and `tests/preview.rs`: most of theirs' delta was already in
  d049 (the deleted private resolvers are absent in the result, every theirs
  `+` line is present, and `diff ff096 4e3e` is additions only, 93 and 76
  lines). The merge effect is the remaining 9 and 89 lines, exactly the
  theirs hunks d049 lacked.

**F-279 onto 4e3edbad (34 paths changed by theirs, 71 by ours).**
Twenty-four equal theirs with ours untouched. Eight content merges (README.md,
docs/lld/cache.md, use.html, eslint.config.js, measure.rs,
crates/ocelli-dicom/src/lib.rs, session.rs, page.html,
boundary.wasm.test.ts). Every content merge's changed-line set equals theirs'
changed-line set exactly, in both directions. No ours-only path reverted.

**window-link.mjs.** Base `b0126b58` (older), ours `be550884` (F-274 final),
theirs `be550884`. F-279's own delta moved it to the same blob F-274 landed,
so the result `be550884` is both sides' content. Correct.

**window.mjs.** Base `c8c29d41` (F-274's base), ours `018162b2` (F-274
final), theirs `75b7ccb6`, result theirs. Checked that none of F-274's 193
added lines is among the 3 lines the merge removed (those three are
`function slice(...)`, and two `shortEl(0x0028, ...)` rows, all rewritten by
F-279). F-279 was built on top of F-274's window.mjs. Nothing lost.

## 2. Hand-resolved hunks

### 2a. bin/ocelli.sh, union

Result line 70: the GATES description lists `window-link.mjs` once, between
`auto.mjs` and `histogram.mjs`, with every suite both sides listed and the
d049 F-ID list intact. Result lines 336 to 338: `histogram.mjs`, then
`window-link.mjs`, then `window-link.mjs --browser --viewer "${CARGO_TARGET_DIR:-target}/release/ocelli-folder-viewer"`,
each ending in `&&`, then `dicomweb.mjs`. Read the whole arm (lines 309 to
359): one `&&` per line, the `viewer_browser_binary="$(...)" &&` assignment
is intact, the arm closes with `launcher.mjs ;;`. Quoting is balanced. No
duplicated line.

**S1. The window-link functional arm runs before the step that builds the
binary it needs.** bin/ocelli.sh:338 passes
`${CARGO_TARGET_DIR:-target}/release/ocelli-folder-viewer` and
window-link.mjs:1514 does `statSync(viewer).isFile()` and throws "the
supplied viewer is not a file". The composition's own pattern, at lines 342
to 345, is `viewer_browser_binary="$(... ensureViewerBinary("release", true))"`,
which runs `cargo build --release` and locates the binary
(tools/bench/src/viewer_work.mjs:306). F-274's base e07b had no such step, so
F-274 could not have used it, but the composition is where the two met and
the coordinator chose the order. On a tree where the release binary has not
been built, the gate fails at line 338 with a misleading message, one line
before the step that would have built it. Correct content: place the two
window-link lines after the `viewer_browser_binary` assignment and pass
`"$viewer_browser_binary"` to `--viewer`, or at minimum run them after it.

**N1. Description order and run order disagree.** Line 70 lists
`window-link.mjs, histogram.mjs`, the arm runs `histogram.mjs` then
`window-link.mjs`. Every other suite in that line is listed in run order.
Swap the two names in the description, or the two lines in the arm.

### 2b. session.rs, commit_current_frame

Result lines 373 to 407. Order: Stale (ticket), Stale (`self.bulk.take()`),
Length, Length, Viewport, then the F-279 shape check (lines 388 to 401), then
`self.adopted_payload = None;` (line 402), then `remember_frame`, `last_meta`,
`set_loading(false)`, `adopt_cpu_source`.

**The ordering is correct.** `adopted_payload` names the payload currently
displayed and is what `apply_frame_commands_with_aspect` (line 788) matches
the caller's identity against. Every pre-existing refusal in this function
(Length, Viewport) returns after consuming the bulk slot and before touching
any displayed state, and `clear_selected_source` (line 358) is the only other
place that resets it, together with `last_meta` and `last_frame`. A Shape
refusal that left the displayed frame in place but retired its adopted
identity would make a valid aspect transaction on the still-displayed frame
return 0, a state no other refusal produces. docs/lld/cache.md in the result
says a Shape refusal "preserves the previous samples, metadata, generation,
visible output and cache entry", which the chosen order honours. The F-279
test `a_shape_refusal_and_a_contentless_commit_are_not_cached` (line 3684)
asserts `last_frame` empty, `last_meta` None and `bulk_ticket` 0 after Shape
on a fresh session, consistent with the order.

**S2. Nothing pins the interaction the composition created.** The mutation
"reset `adopted_payload` before the shape check" passes every test in the
result. `cached_session` (line 3174) adopts no payload, so the F-279 test
above sees `None` either way. `committed_shape_independent.rs` uses fresh
sessions. The F-202 aspect tests (lines 4755 to 4824) never issue a refused
commit between adoption and `apply_frame_commands_with_aspect`. No file under
`crates/ocelli-wasm/tests/` mentions `Shape` together with `adopted` or
`aspect`. Correct content: one test that adopts through
`commit_cached_frame`, submits a wrong-shape commit, asserts
`Err(SessionError::Shape)`, then asserts `apply_frame_commands_with_aspect`
with the original identity still returns 1. Mutating line 402 above line 388
must turn it red.

### 2c. page.html, applyRegion

Result lines 7998 to 8033. Entry `if (remoteOwns(vp)) return;` (F-202),
`currentImage`, the F-279 `NO_WINDOW` branch for neither-mono-nor-colour, the
F-279 origin check against `origin.image`, `origin.loadToken` and
`displayedImage(vp)`, then token, index and choice, then `still()` carrying
`!remoteOwns(vp) &&` (F-202) and the F-279 `displayedImage(vp) === image`
term, then `loadLibrary()`, `if (!still()) return;`, the `!core` notice, the
fetch, the second `still()`, `windowRegion`, `chooseWindow`. Both intents
are present once each and the F-202 guard inside `still()` now also covers a
remote takeover during the library load, which is the stronger of the two
behaviours.

- Single call site: line 8465 passes `drag.region` as `origin`, and line 8280
  builds `drag.region` with `image: displayedImage(vp), loadToken:
  vp.loadToken`. The only other `drag.region` uses are `clearRegionBox()`
  guards at 2149 and 5332 and the move handler at 8379 to 8383.
- `NO_WINDOW` is declared once (line 1170) and used at 7805 and 8003. The
  literal "This image has no window to set." appears once, at the
  declaration.
- `displayedImage` is defined at 1516, `remoteOwns` at 2103,
  `setWindowNotice` at 4652.
- The rest of F-279's 32-line page.html delta: `NO_WINDOW` constant and its
  use in `syncWindowList`, the `drag.region` shape, the call site, and
  `copyWindow` line 11609 `from: "manual"`. None touches a `signalDisplayed`
  path (66 occurrences, all in waveform code) and `copyWindow` in the result
  keeps both F-202 `remoteOwns` guards (lines 11597 and 11605) around the
  F-279 change. The composed `copyWindow` also keeps F-274's `shown`
  (`fileWindowNumbers`) branch at 11602 and 11625 to 11628.

## 3. Content merges

All eight F-279 merges and all six F-274 merges have changed-line sets equal
to theirs' deltas in both directions (section 1). Placement read for each:

- README.md: F-274's linked-window paragraph (lines 386 to 395) and F-279's
  added sentence (389 to 391) sit in the same paragraph without
  contradiction. F-279's region-window rewrite lands in the window paragraph
  (456 to 470). No duplicated line over 50 characters in the file.
- docs/lld/cache.md: header F-ID list gains `F-279` once, the `DecodedFrame`
  row is reworded once, the new `## Shape admission` section appears once.
  No duplicated line.
- use.html: one new paragraph, one reworded Stage 4 paragraph. No duplicated
  `<p>`.
- eslint.config.js: `drag`, `loadLibrary`, `applyRegion` land inside the
  `examples/folder-viewer/tests/browser/**/*.mjs` globals block (lines 606 to
  682), the same block F-279's own tree used. No duplicate key inside that
  block.
- measure.rs, preview.rs, tests/preview.rs, auto.mjs,
  boundary.wasm.test.ts: no duplicated `fn` or test name introduced (the
  three repeated names in preview.rs, `bytes`, `empty`, `reply`, are methods
  that already repeat seven times in e07b).
- crates/ocelli-dicom/src/lib.rs: F-279's `icc_profile_element` re-wrap of the
  `frame_open` block lands once, no duplicated `mod` or `pub use` line, no
  duplicated exported name across the `pub use` blocks.

Noted, not counted, because it is F-279's own text rather than a composition
effect: README.md says a copied region window reads `manual` twice, at lines
389 to 391 and again at 458. Both sentences are in `diff bca5 1724`.

## 4. F-241 review documents

`diff e07b ff096` for the three `.claude/reviews/F-241-*-codex-pass-1.md`
files changes 1, 2 and 1 lines. Byte check: every removed line contains
`E2 80 93` (U+2013), no added line contains a non-ASCII byte, and each removed
line equals its added line after replacing U+2013 with `-`. Prose-only.

## Verdict

The claim holds: for every path the result is theirs, ours, or a content
merge carrying both sides' changed lines exactly once, with nothing from
F-274, F-279 or the composition lost. The two hand-resolved code hunks are
resolved the right way. The findings are about the order of two gate lines
and an unpinned ordering in `commit_current_frame`.

0D/2S/1N
