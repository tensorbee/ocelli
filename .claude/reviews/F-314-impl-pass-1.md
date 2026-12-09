# F-314 implementation, review pass 1

Reviewer: independent agent, not the author.

Tree reviewed: the staged change set in `/data/projects/ocelli-f314`, branch
`work/f-314-claude` on `4b762db2`, 13 files. Mutations and challenge tests ran
in a private worktree under the scratchpad with the staged patch applied, since
removed. The index and the canonical worktree were not touched. Plan:
`.claude/plans/F-314-design.md`, AC1 to AC14.

**Count: 0 defects, 0 smells, 3 nitpicks.**

## The standard, read at source

Each citation was read in the current PS3.3 on dicom.nema.org, not from the
comments.

| Citation | What the text says | Holds |
|---|---|---|
| A.14.3, Table A.14-1 | Modality LUT C.11.1 is "C - Required if Pixel Intensity Relationship (0028,1040) is LOG" and "U - Optional if ... DISP". VOI LUT is U | yes |
| C.8.7.1.1.2 | LOG: "A Modality LUT shall be included with the image to allow it to be scaled back to its proportional value to X-Ray beam intensity". DISP: "Ready to be displayed" | yes |
| A.47-2 | 27 functional group macros. Pixel Intensity Relationship LUT is present, Pixel Value Transformation is not | yes |
| C.7.6.16.2.13.1 | the Pixel Intensity Relationship LUT is "not as replacement of the Modality LUT in the display pipeline" | yes |
| C.11.1 | Rescale Slope and Intercept are 1C, required when the sequence is absent and "Shall not be present otherwise" | identity when absent holds |

The reference was read in `tools/oracle/node_modules/@cornerstonejs/dicom-image-loader`
at 5.8.2: `isModalityLUTForDisplay` skips `12.1` and `12.2.1` only, as D-39 says.

## Questions from the lead, answered by execution

- **Enhanced classes and (0028,9145).** `modality_lut_element` returns `None`
  before `resolved_recurring` runs, so the skip holds wherever the sequence
  stands. AC3 and AC4 cover the shared item. A reviewer test moved the item
  into a Per-frame Functional Groups item for XRF (skipped) and for CT
  (applied, proving the per-frame location is read at all). Both pass.
- **Which SOP Class UID.** `modality_lut_skipped` reads (0008,0016) from the
  data set through `multi.metadata()`. A reviewer test built a file whose data
  set says XA and whose meta header (0002,0002) says CT: the sequence is
  skipped. The meta header is not consulted.
- **Remote route, SOP Class UID missing.** `is_some_and` answers false, so the
  sequence applies, the pre-F-314 behaviour and the reference's behaviour
  (`undefined !==` both UIDs). Documented in the plan and the docstring.
- **Every reader of (0028,3000).** grep over `crates`, `examples`, `packages`,
  `tools` and `scripts` for `0x3000`, `00283000`, `MODALITY_LUT_SEQUENCE` and
  `ModalityLUTSequence`. The readers are `modality_lut_item`,
  `voi_second_is_signed`, `frame_lut_tables`, `frame_has_modality_lut_sequence`,
  all through `modality_lut_element`, and `volume.rs` `plane_record` through
  `frame_has_modality_lut_sequence`. The rest are not readers of an image's
  stage 1: `grayscale_presentation_state.rs:640` refuses a GSPS that carries
  one, `overlay.rs:53` and the two `0x6000, 0x3000` hits are Overlay Data,
  `tools/oracle/page/reference_loader.mjs:113` and
  `tools/bench/auto_window_reference.py:121` refuse any sequence, which is a
  refusal and not a value. `packages/` holds no reader. `group_has` in
  `frame_presentation.rs` is generic and no longer called with the Modality
  LUT tag.
- **Hand-computed values.** Descriptor `[4, 2, 16]`, data `[10, 20, 30, 40]`,
  PS3.3 C.11.1.1.1: stored 0 clamps to 10, 2 is entry 0 = 10, 3 is entry 1 =
  20, 5 is entry 3 = 40, 7 clamps to 40, so the CT row `[10, 10, 20, 40, 40]`
  holds. Rescale 2 and 7 on stored 3 is 13. The range window over `[0, 7]` is
  centre 3.5 (0x40600000) and width 7 (0x40E00000), and over the table output
  it would be centre 25 width 30. The VOI descriptor word 0xFC00 is -1024 as SS
  and 64512 as US, and C.11.2.1.1's signedness rule gives SS for signed pixels
  with no table and no rescale, US behind an applied table. All recomputed.
- **Code 100.** `=> 100,` and `[100, "` searched in `volume.rs` and
  `volume-worker.js` of the canonical tree and all four other worktrees, plus
  every plan in each. Only F-314 claims 100. The highest other code is 99 in
  every tree. `REFUSAL_NAMES` in `volume-worker.js` is the only JS refusal
  table (grep for `REFUSAL_NAMES` and for neighbouring names), it carries
  `[100, "voi-lut-sequence"]`, and the Rust `name()` agrees. The duplicate-key
  parse test passes.
- **VOI LUT refusal locations.** `group_has(&multi, 0, FRAME_VOI_LUT, ...)`
  resolves per-frame, then shared, then top level. The volume route refuses a
  multiframe source before `plane_record`, so frame 0 is the only frame. A
  series with a window pair and no VOI LUT Sequence is unaffected: the control
  test and the ten existing `window: Some` volume tests construct.
- **D-39 numbering.** This tree ends at D-37 and the canonical tree carries
  D-38 from F-310, so D-39 is free and lands in order at integration.
  `deviation_check.py` is OK.

## What was executed

| Check | Result |
|---|---|
| `cargo test -p ocelli-dicom` | all pass |
| `cargo test -p ocelli-wasm`, default, `decode-worker`, `volume-worker` | all pass |
| `cargo clippy --all-targets -D warnings`, ocelli-dicom and ocelli-wasm in the three feature sets | exit 0, only the third-party `brotli-decompressor` cfg warnings |
| `cargo fmt --check` on both crates | clean |
| `vitest run volume-worker.test.ts` | 86 pass |
| `bin/ocelli.sh gate prose` | green |
| `scripts/deviation_check.py` | OK |
| Reviewer challenge tests, meta header disagreeing and per-frame item | 2 pass |

## Mutations

| Mutation | Result |
|---|---|
| XRF `1.2.840.10008.5.1.4.1.1.12.2` changed to `.12.9` in `MODALITY_LUT_SKIPPED_CLASSES` | 3 red in `xa_modality_lut.rs`, 1 red `xa_and_xrf_skip_the_modality_lut_on_the_decode_route` |
| The volume VOI LUT check made top-level only (`metadata.get(VOI_LUT_SEQUENCE).is_some() &&`) | `a_voi_lut_sequence_refuses_by_name` red on the shared case |

Both files restored and confirmed with `cmp` before the worktree was removed.

## Nitpicks

### N1. A space-padded SOP Class UID is not matched

`crates/ocelli-dicom/src/frame_open.rs:922-929`. `semantic_text` trims only the
trailing NUL for UI, PS3.5 6.2, so an XA file whose UID carries a trailing
space, which is non-conforming but occurs in legacy files, keeps its sequence,
while the reference's `dataSet.string()` trims and skips. The crate treats UIDs
this way everywhere, so this is recorded rather than asked for.

### N2. The Frame VOI LUT citation names the macro without the LUT

`crates/ocelli-wasm/src/volume.rs:122-124` cites PS3.3 C.7.6.16.2.10 for "the
functional group a VOI LUT Sequence stands in". The macro that places a VOI LUT
Sequence inside (0028,9132) is the Frame VOI LUT With LUT macro,
C.7.6.16.2.10b. The tag is right, the section is the neighbour.

### N3. The volume fixtures plant zero-item sequences only

`crates/ocelli-wasm/src/volume.rs:9824-9851`. Every planted (0028,3000) and
(0028,3010) is an SQ with no item, which the 2D routes refuse as malformed. The
presence check does not read items, so the refusal holds for a populated item
too, but no volume test plants one.

## Not exercised

- The browser path: no folder-viewer browser run of an MPR refusal reading
  `voi-lut-sequence`.
- The folder-viewer preview's `modality_blocked` on an XA file, read and not
  run.
- AC12, the oracle on an XA row. The corpus holds no XA or RF row, and the
  reference loader refuses any Modality LUT Sequence.
- The decode module size, covered by the operator's sprint-end re-baseline.
