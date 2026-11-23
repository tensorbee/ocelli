# F-274 and F-279 composition, independent review, pass 3

**Reviewer**: Claude (Fable 5.1), independent, read-only, git plumbing against
the canonical object database. No build, no cargo, no node, no browser.
Bounded to the repairs of pass 2's findings, tree `b7813d72` over `14878fbf`.

## What moved

`git diff-tree -r 14878fbf b7813d72` names **four** paths, not three:
crates/ocelli-dicom/Cargo.toml, docs/hld/DEVIATIONS.md,
examples/folder-viewer/tests/browser/window-link.mjs, and
**examples/folder-viewer/tests/browser/forget.mjs**, undisclosed. See S1.

## 1. window-link.mjs (pass 2 S1 and N1)

Correct, derived from the rule, and each half is red on its own.

Derivation: `.claude/plans/F-202-design.md` D1 at line 2666 says
"`copyWindow`, `copyZoom` and the link scroll skip a viewport whose field is
true", the target half verbatim. The source half follows from the same
paragraph, where the field check sits in `chooseWindow`, `resetView` and the
pointer handlers ahead of the bail, so no input on a remote cell reaches
`copyWindow`. The three observables (the target's pair, its `windowChoice`,
the empty `showIndex` list) are the states D1 says must not move.

Independence, read against the composed `copyWindow` (page.html 11593 to
11639). Remove only the source guard at 11597: the first half still skips the
remote target at 11605, the second half writes `PRIOR_OVERRIDE` (centre 11)
over the target's (1, 2), bumps `windowChoice` to 4 and pushes a `showIndex`
call, so "remote-owned source was copied from" fires. Remove only the target
guard at 11605: the second half returns at 11597, the first half writes the
target, so "remote-owned target was written" fires. `fresh` clears
`state.remote`, `CONTROLS` has twelve ids, the old-body red set is the eight
ids sorted, and the override-copy comment (788 to 790) names F-279 AC1.

**N1.** Header line 45 still reads "No remote F-202 interaction is
implemented by this local-page suite." The remote-owner control is exactly
that. Correct content: "The remote-owner control is the one F-202 interaction
this suite exercises, through a sandbox `remoteOwns`."

## 2. crates/ocelli-dicom/Cargo.toml (pass 2 S2)

The comment is accurate on every clause. `EXPECTED_NO_STD_CRATES` is cache,
core, geom, pixel, seg, viewport, volume, and ocelli-dicom's dependents are
ocelli-wasm, the two examples and the oracle. `decode-worker` enables
`ocelli-codec/image`, `image` lists `dep:oxideav-core`, and oxideav-core
0.1.35 depends on `serde_json = "1"` with defaults. The video route declares
ocelli-codec `default-features = false, features = ["video"]` with `video =
[]`, and `VIDEO_ALLOWED` names no oxideav crate.

The growth: 3,073,895 against `ceiling_bytes` 3,090,962 leaves 17,067 bytes
(0.55 percent), and 5,736 over F-279's 3,068,159 is 0.19 percent. Nothing
beyond this record is needed for the repair. Two facts for the sprint review,
neither caused here: the module is 130,121 bytes above its recorded 2,943,774
with no `measured_history` entry after build `10dc3db1`, so the next addition
needs a deliberate `--accept-video`, and none of the disclosed numbers appears
in the tree, so this review is their only durable copy.

**S2. "Measured by the wasm-video size gate" names a gate the receipts did
not run and that is red on this tree for an unrelated reason.** The receipts
are the build arms `wasm-video` (bin/ocelli.sh 806 to 834) and `wasm-decode`
(794 to 803), which run no size check. The gate is `gate wasm` (433 to 443):
`decode_graph_check.py`, the builds, clippy, then `pin_and_size_check.py
--with-size`, which runs render, decode and video checks together (754, 768,
769). On this tree it fails before the video number:

- `decode_graph_check.py` 106 to 107 refuses a non-empty `decode-worker`, and
  175 onward refuses any feature outside `video-worker` naming ocelli-codec
  or ocelli-dicom. F-202's `decode-worker` (Cargo.toml 147 to 152) names both.
- `ci/wasm-decode-size.json` records 16,455 bytes, ceiling 17,277. The
  disclosed decode module is 2,204,330 bytes, which `check_decode_size` (577
  to 603) rejects.

Both are F-202's facts, present since d049 and outside this bound. They
matter because the comment and the D-26 sentence cite the gate as the bound,
and pass 2's receipt "bin/ocelli.sh wasm exit 0" was the render build arm
(781 to 792), not the gate. Correct content: "bounded by
`ci/wasm-video-size.json`'s ceiling, measured 3,073,895 of 3,090,962 bytes on
b7813d72". Before sprint verification, F-202's decode record and
`check_features` need the amendment the manifest comment at 108 to 113
already describes.

## 3. docs/hld/DEVIATIONS.md, D-26

True clause by clause: D-18's row says "`ocelli-dicom` also leaves the
repository's self-selected `no_std` set", the entry is `features = ["std"]`,
waveform.rs 205 is `serde_json::to_writer` into a `std::io::Write`, no
`EXPECTED_NO_STD` crate depends on ocelli-dicom, the video worker is the one
shipped graph whose serde_json features change, and `check_video_size` is the
bound. D-26 is the right row: it governs serde_json's feature posture, D-18
governs dicom-rs. The sentence is voice-clean.

**N2.** The sentence is not "at the end of its third column". It sits after
"The cost is a deliberate re-baseline of `ci/wasm-size-budget.json`." and
before the "`bin/ocelli.sh wasm` on 2026-10-27 measured" sentence, separating
the re-baseline from its evidence, and the column still ends with "The
recorded number does not close gate A4." Move it after that last sentence.

## 4. The undisclosed path

**S1. forget.mjs changed without disclosure.** `observeLate` (288 to 296)
gains a `requestfailed` listener setting `lateStatus` to `failed
<errorText>` when the held preview is aborted. Against its consumer
(`lateProblems` line 84, anything other than 410 is a problem) the verdict is
unchanged, so the edit only shortens the 10 second wait and names the cause.
Benign as content, but a bounded review cannot vouch for an undisclosed path,
and the edit's own comment ("the page may abort its own in-flight preview
when the folder changes") describes a page behaviour that, if the composition
now does it, makes the late check red for a reason no repair here addresses.
Say why the edit was made and whether the late check passes on b7813d72.

## Verdict

Items 1 and 3 are correct, with one stale header line and one misplaced
sentence. Item 2's comment is accurate, but its "measured by the gate" clause
cites a gate that was not run and is red on this tree for F-202's
decode-worker record and graph check (S2). One path moved undisclosed (S1).

0D/2S/2N
