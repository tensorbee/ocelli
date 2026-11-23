# F-274 and F-279 composition, independent review, pass 2

**Reviewer**: Claude (Fable 5.1), independent, read-only, git plumbing against
the canonical object database plus one read of a registry crate manifest on
disk. No build, no cargo, no node, no browser. Bounded to the coordinator's
repairs between pass 1's tree `045f6af1` and the current tree `14878fbf`.

`git diff-tree -r 045f6af1 14878fbf` names exactly five paths: bin/ocelli.sh,
crates/ocelli-dicom/Cargo.toml, crates/ocelli-dicom/tests/dicomweb.rs,
crates/ocelli-wasm/src/session.rs and
examples/folder-viewer/tests/browser/window-link.mjs. Cargo.lock did not
move.

## 1. bin/ocelli.sh (pass 1 S1 and N1)

Correct and complete. The two window-link lines now sit at 345 and 346,
directly after the `viewer_browser_binary="$(...)" &&` assignment closes at
344, and the browser run passes `"$viewer_browser_binary"`. Every line from
`"$0" wasm &&` to `waveform-lifecycle.mjs &&` ends in `&&`, the only
exceptions being the three inner lines of the `$(...)` node heredoc, which
are inside the quoted command substitution, and the final `launcher.mjs ;;`.
The description at line 70 names 27 suites, and extracting the `node
.../browser/*.mjs` invocations from the arm in order gives the same 27 names
in the same order, with `window-link.mjs` once in the description for its two
invocations and `remote-waveform.mjs at DPR1/2` for its two. A test cannot go
red for this, it is a shell script read by hand, and the first gate run on an
unbuilt tree is the check.

## 2. session.rs, `shape_refusal_of_a_later_commit_keeps_the_adopted_payload`

Correct, and it would go red. The test is at lines 4804 to 4830, before
`aspect_transaction_ticket_and_legacy_commit_refusals_preserve_the_current_camera`.

Derivation. The comment cites docs/lld/cache.md's sentence ("preserves the
previous samples, metadata, generation, visible output and cache entry") and
F-202's rule that a successful commit clears the adopted identity. The
assertions are the observable consequences of those two sentences: the
visible output is unchanged (`cpu_frame()` equals the pre-refusal bytes) and
the aspect transaction on the original identity still returns 1. Neither
reads implementation state such as `adopted_payload` directly, and the
identity used is the one `aspect_source` published, not one reconstructed
from the session. That is derivation from the two documents, not from the
code.

Shape mutant. `aspect_source` commits a 4 by 4 frame with 64 bytes (16 mono
samples). 60 bytes is 15 f32 samples: a multiple of four, so it is not the
pre-F-279 non-multiple-of-four case, and it is neither 64 (mono) nor 192
(RGB) for 16 pixels. The comment's "neither 16 nor 48" counts samples where
the check counts bytes, which reads correctly either way. `commit_cached_frame`
reaches `commit_current_frame` because index 0 and the live epoch pass the
`Selection` check at line 300, the ticket is current, `len` equals the slot
length and the viewport is 7, so the first refusal that can fire is Shape,
and `assert_eq!(..., Err(SessionError::Shape))` pins that. Generation 10 and
content 56 differ from the adopted 9 and 55, a second observable if needed.

Receipt consistency: with the reset moved above the shape check,
`adopted_payload` becomes `None`, line 788's `self.adopted_payload !=
Some(identity)` is true and `apply_frame_commands_with_aspect` returns 0,
which is the red the coordinator reports.

## 3. window-link.mjs

**(b) override-copy, correct and still rejecting.** The plans agree with the
amendment: F-279's plan item 1 (line 513 onwards) names
`from: "manual"` on the override branch with the source keeping `region`,
and F-274's plan at 1158 to 1164 names F-279 as the story that changes that
line and says no F-274 AC asserts against it. The control at 768 to 776 now
wants center 7, width 9, fn `LINEAR` and from `manual`. Wrong
implementations rejected: dropping the copy (`sent` null), carrying the
source's own word (`from: win.from`, which is what the old body does and why
the red set at 836 correctly gains `override-copy`), inventing any other
word, and altering the pair or the function. The `wrong-function` mutation
at 843 still targets F-274's `shown` branch, which the composed page keeps
at 11626. Confirmed in the composed tree: `copyWindow` line 11609 writes
`from: "manual"`.

**N1. Stale block comment.** Line 765 still reads "The override copy,
unchanged by this story. Wrong implementation rejected: dropping the override
copy, or inventing a different `from`." The control below it now encodes a
change to that line and demands a `from` that differs from the source's.
Correct content: "The override copy, which F-279 AC1 relabels. Wrong
implementation rejected: dropping the override copy, carrying the source's
own `from`, or inventing any word other than `manual`."

**(a) remoteOwns stub, correct as a repair, and a positive case is
warranted.** The composed `copyWindow` calls `remoteOwns(source)` at 11597
and `remoteOwns(vp)` at 11605, so the sandbox needed the name, and `() =>
false` with its comment is the honest minimum. But nothing anywhere makes
either guard red-capable:

- `page-remote.test.ts` 810 to 836 is the only harness that calls
  `copyWindow` with a remote owner. It calls it on an owned source whose
  `shownViewports` is `[vp]`, which the `vp === source` skip at 11604 handles
  with or without the guard, and asserts nothing about `copyWindow`'s
  effect. Its target-owned half exercises `copyZoom` and `linkRequest` only.
- `remote-display.mjs` has no window-link scenario.
- The window-link sandbox returns `false` for every cell.

**S1.** Deleting lines 11597 and 11605 from page.html leaves every test in
the tree green. The sandbox already has everything a positive case needs:
`remoteOwns: (vp) => vp.cell === state.remoteCell` and two controls, a
remote target that keeps its own window and `windowChoice` after a copy, and
a remote source that sends nothing. Each would be red against the composed
page with the guards removed and green with them present. This is F-202's
guard rather than F-274's contract, which is why it is a smell and not a
defect, but the window-link self-test is the one harness that runs the real
`copyWindow` body against a fake `remoteOwns`, so it is the cheapest place.

## 4. crates/ocelli-dicom/Cargo.toml, serde_json std

The repair is correct and necessary. `waveform.rs` line 21 imports
`std::io::Write` and line 205 calls `serde_json::to_writer`, which exists only
under serde_json's `std` feature. The workspace entry (Cargo.toml line 201) is
`default-features = false, features = ["alloc"]` under D-26, so a graph that
builds ocelli-dicom without a neighbour enabling `std` fails to compile, and
`cargo test -p ocelli-dicom` hid it because the ocelli-codec dev-dependency
carries default features. ocelli-dicom is a `std` crate by design
(scripts/no_std_check.py line 14, D-18), it is not in `EXPECTED_NO_STD_CRATES`,
and with `resolver = "3"` a per-package `cargo check -p ocelli-viewport
--target wasm32-unknown-unknown` does not unify ocelli-dicom's features, so
the nostd receipt follows from the manifests.

**S2. The cargo tree reading is right for two graphs and wrong for the
third.** The claim was that the decode-worker and video-worker graphs already
carried serde_json `std` through oxideav-core via ocelli-codec.

- decode-worker: `ocelli-codec/image` is on, `image` lists
  `dep:oxideav-core` (ocelli-codec Cargo.toml features), and oxideav-core
  0.1.35's manifest in the registry depends on `serde_json = "1"` with
  default features. Correct.
- Native binaries (folder viewer, example server, oracle): ocelli-codec with
  default features, same path. Correct.
- video-worker: ocelli-wasm line 196 declares ocelli-codec with
  `default-features = false, features = ["video"]`, and ocelli-codec's
  `video` feature is `[]`. No oxideav-core. `scripts/decode_graph_check.py`'s
  `VIDEO_ALLOWED` names neither oxideav crate, so had oxideav-core been in
  the video graph that guard would already be red. Before this repair the
  video module's serde_json was alloc-only (ocelli-viewport and ocelli-wasm's
  own entries, both workspace). After it, serde_json gains `std` in the one
  shipped wasm module that F-241 sized separately.

The practical consequence is bounded: `bin/ocelli.sh wasm` runs `wasm-video`
and its size gate against `ci/wasm-video-size.json`, and the receipt says
exit 0, so the module is within budget. What is wrong is the sentence, and
it lives in two places: the coordinator's disclosure, and by implication the
Cargo.toml comment, which says "whichever neighbour happens to be in the
build" without naming the graph that has no such neighbour. Correct content
for the comment: add "In the video-worker module no neighbour enables it, so
this entry is what turns serde_json's `std` on there, measured within
`ci/wasm-video-size.json`."

**D-26.** The row's rationale is that the workspace entries stay alloc-only
so the no_std gate stays green, and that holds. But the row also records the
measured cost of "serde_json enters the shipped module" for the render
module, and the video module now carries a different serde_json feature set
than it did when F-241 sized it. One sentence is warranted, not a new row:
that `ocelli-dicom`, a std crate under D-18, enables serde_json's `std` on its
own entry for F-265's `to_writer`, that this does not reach any
`EXPECTED_NO_STD_CRATES` graph, and that the video module's size gate is the
measurement. Without it, the next reader of D-26 who finds a
`features = ["std"]` entry will read it as a departure from the row.

## 5. crates/ocelli-dicom/tests/dicomweb.rs

Correct, and all three rejections hold. The manifest's column 3 is
`transfer_syntax`, `corpus_transfer_syntaxes` reads it, and the corpus today
holds 25 distinct UIDs: 19 image and 6 video (`.4.100`, `.4.100.1`, `.4.102`,
`.4.102.1`, `.4.107`, `.4.108`, 8 rows). `KNOWN_TRANSFER_SYNTAXES` has 35
entries, so `selected.len() - image.len() == 16` and `image` has 19.

- Catalogue missing a corpus image syntax: `registry.capability` for a UID
  outside the catalogue is `Unknown`, not `Stream`, so the UID lands in
  `corpus_image` and not in `image`, and `assert_eq!(image, corpus_image)`
  fails. Red.
- Catalogue carrying an image syntax the corpus lacks: `image` has the extra
  member. Red.
- Corpus video row the catalogue does not know: if the video module knows
  the UID, it is `Stream`, falls into `corpus.difference(&corpus_image)`, and
  `selected.contains` is false. If the video module does not know it either,
  it is `Unknown`, classified image, and the equality fails. Red both ways.

Two notes, not counted. The subset assertion is a bare `assert!` and will
not name the offending UID the way `assert_eq!` prints both sets. The number
of corpus video rows is not pinned here, which is consistent with the comment
("a subset of the sixteen") and with the manifest being counted elsewhere.

## 6. Anything else

Nothing. Five paths, listed above. The pass 1 report file is untracked.

## Verdict

Items 1, 2, 3(b) and 5 are correct and complete, and 2 and 5 go red when
wrong. Item 3(a) is a correct repair that leaves F-202's two `copyWindow`
guards without any red-capable pin (S1). Item 4 is a correct and necessary
repair whose disclosure misreads the video-worker graph (S2), and D-26
deserves one sentence.

0D/2S/1N
