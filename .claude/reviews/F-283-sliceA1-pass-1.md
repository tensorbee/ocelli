# F-283 slice A1, review pass 1

Commit 23584f4c on base 554309bc. Scope: the Image Laterality inspect
field in `examples/folder-viewer/src/preview.rs`, and the optional NUM
`unitVersion` across `packages/core/src/sr.ts`, `packages/core/src/tid1500.ts`,
`examples/folder-viewer/src/mark-documents.mjs` and `docs/lld/public-api.md`.

## Defect

None.

## Smell

None.

## Nitpick

1. **The dcmjs line citation is from 0.52.0, the pin is 0.52.2.**
   `examples/folder-viewer/src/mark-documents.test.ts:1472` (new) and
   `examples/folder-viewer/src/mark-documents.mjs:454` (reworded) cite
   "dcmjs's Cobb writer, 22070 to 22088". `packages/core/package.json:30`
   pins dcmjs 0.52.2, and in its `build/dcmjs.es.js` the Cobb class runs
   from 22147 and `CodingSchemeVersion: "1.4"` sits at 22180. Lines 22070
   to 22088 of that file are the end of the segmentation adapter.
   `mark-documents.mjs:56-60` says the numbers were read from 0.52.0, so the
   citation is honest about its source but a reader checking it against the
   installed pin lands on the wrong code. Failure scenario: a later reviewer
   follows the citation to verify the version and finds no Cobb writer there.
   Fix: cite 0.52.2 `build/dcmjs.es.js` 22147 to 22186 (version at 22180) in
   the two lines this commit touched, or name 0.52.0 beside the numbers.
2. **The empty Image Laterality fallback is unpinned.**
   `examples/folder-viewer/tests/preview.rs:2283-2305`. `laterality_of`
   (`preview.rs:4070-4076`) falls back to (0020,0060) when (0020,0062) is
   present but empty or all spaces, because `optional_text` trims spaces and
   reports an empty value as absent. That is the right reading: a zero
   length value conveys no laterality, PS3.3 C.7.3.1 makes Laterality
   required when Image Laterality is "not present", and every neighbouring
   inspect text goes through the same `optional_text` trim. The test has no
   case for it, so a rewrite to `object.element(IMAGE_LATERALITY).is_ok()`
   as the guard would stay green while an empty 0062 hid a valid 0060 R.
   Fix: add a fifth case, 0062 as two spaces with 0060 R, expecting R.
3. **Frame Laterality (0020,9072) is not read.** `preview.rs:4066-4076`.
   PS3.3 C.7.3.1's condition names Frame Laterality, in the Frame Anatomy
   functional group, beside Image Laterality as a reason Laterality may be
   absent. An enhanced multi-frame object carrying laterality only per frame
   reports an empty field, so AC10's readout declines nasal and temporal.
   That direction is safe, it names nothing rather than the wrong side, and
   the lead ruling of 2026-11-24 scopes the read to 0062 then 0060. Fix:
   none required this slice. Name it in the field's doc comment or the
   More row as the known limit.

## Verified clean

- **Standard, Image Laterality.** PS3.3 C.7.6.1 Table C.7-9 (current
  edition, fetched): Image Laterality (0020,0062), Type 3, enumerated values
  R, L, U, B, and the note that Laterality (0020,0060) is series level and
  must be absent when Image Laterality differs within the series. Reading
  0062 first is correct, it is the more specific attribute.
- **Standard, Laterality.** PS3.3 C.7.3.1 Table C.7-5a: Laterality
  (0020,0060), Type 2C, enumerated values R and L, required when the body
  part is paired and Image Laterality, Frame Laterality or Measurement
  Laterality is not present. The fallback order matches. U and B pass
  through verbatim, and the page consumer names only L or R.
- **Standard, Coding Scheme Version.** PS3.3 Table 8.8-1: (0008,0103) is
  Type 1C, required only when the designator does not identify the code
  unambiguously, "May be present otherwise", and shall not be present
  without a designator. The writer only ever writes it beside
  `CodingSchemeDesignator: "UCUM"`. PS3.3 8.2 says it may be used if
  necessary to resolve ambiguity and is not required for backward
  compatible revisions. Optional per item is the conforming shape, and the
  test comment at `tid1500-groups.test.ts:532-537` and the LLD sentence say
  so accurately.
- **UCUM 1.4.** The plan claims 1.4 is what the reference writes, not
  UCUM's current release. dcmjs 0.52.2 `build/dcmjs.es.js:22180` writes
  `CodingSchemeVersion: "1.4"` in the Cobb angle's
  `getMeasuredValueSequence`, with `deg`, `UCUM` and meaning U+00B0, which
  is exactly the Cobb NUM `mark-documents.mjs:458` now builds. PS3.16
  Table 8-1 lists UCUM without a mandated version.
- **Documents already written still load.** The reader adds `unitVersion`
  only when `CodingSchemeVersion` is non-empty (`tid1500.ts:991,998-1002`),
  so a file without it decodes to the same object as before, and every
  pre-existing `toEqual` round trip in both suites is green. No consumer in
  `mark-documents.mjs` or `page.html` compares NUM shape strictly.
- **No other NUM gains a version.** Only `mark-documents.mjs:458` sets it.
  The length NUM at 450 and the coded NUMs at 291 do not. The example test
  asserts the length unit has none, and the core test asserts a bare tree
  writes none. A mutation writing `"1.4"` by default turned three existing
  core tests red.
- **The reader round trips the version**, in core
  (`readTid1500Groups(bytes)?.groups` equals the tree with the version) and
  in the example through `readTid1500Groups` and `load`.
- **Validation in `copyItem`.** An empty `unitVersion` refuses the item,
  the same rule `unitMeaning` uses (`sr.ts:186-197`).
- **Empty laterality.** Zero length or space-only (0020,0062) is treated as
  absent and falls back, as every neighbouring inspect text does through
  `optional_text`, and an unreadable element is empty, as
  `frameOfReferenceUid` beside it reads. Judged correct (nitpick 2 covers
  the missing pin only).
- **The `Shared.middle` doc comment** names the new field in its order.

### Mutations, each restored with `git checkout`

| Mutation | Result |
|---|---|
| Swap the 0062 and 0060 order in `laterality_of` | `inspect_reports_the_image_laterality` red ("laterality":"R" for the both case) |
| Drop `units.CodingSchemeVersion = item.unitVersion` | core `writes a unit's CodingSchemeVersion...` red, and after `tsc --build` the example `cobb_saves_the_unit_scheme_version_and_a_length_saves_none` red |
| Drop `unitVersion: "1.4"` from the Cobb NUM | example Cobb test red |
| Drop the reader's `unitVersion` mapping | core test red, and after rebuild the example Cobb test red |
| Drop the `unitVersion` carry in `copyItem` (extra) | core test red |
| Write `"1.4"` on every unit (extra) | three core round trip tests red |

### Environment

`examples/folder-viewer/node_modules/@ocelli/{core,react}` are untracked,
ignored symlinks to this worktree's `packages/core` and `packages/react`.
`@ocelli/core` resolves through `packages/core/package.json` `main` to
`dist/`, which is ignored and built by `tsc --build`. The writer and reader
mutations turned the example test red only once `dist` was rebuilt, which
proves the example suite exercises this worktree's core and also means a
stale `dist` would let the example suite pass against old core. `dist` was
rebuilt from the restored sources after each mutation, and the final grep
confirms the restored writer and reader are in it.

### Checks, all on 23584f4c

| Check | Result |
|---|---|
| `cargo test -p ocelli-folder-viewer` (target-f283) | green, 0 failed, the new test passes |
| `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings` | green, warnings only in the dependency `ritk-codecs` |
| `rustfmt --check --edition 2024` on both changed `.rs` | clean |
| `npx vitest run packages/core` | 61 files, 1213 tests green |
| `npx vitest run examples/folder-viewer` | 8 files, 541 tests green |
| `npx tsc --build` | clean |
| `npm run lint` | clean |
| `bin/ocelli.sh gate docs` | ALL GREEN |
| `python3 scripts/prose_check.py` | clean over 2043 files |

`git status` after the review matches the start (`.venv` and
`node_modules` untracked) apart from this report.

F-283 slice A1, pass 1: 0 defects, 0 smells, 3 nitpicks.

Verdict: clean. The slice meets its scope against PS3.3 C.7.6.1, C.7.3.1,
8.2 and Table 8.8-1 and against the dcmjs 0.52.2 reference, every required
mutation goes red, and the nitpicks may be taken in the next slice.
