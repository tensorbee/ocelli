# F-249 review, final tree pass 1

**Reviewed**: `sprint/s48` HEAD `57008d7d` (tree `328e0879`), with the story's
material located through the plan's file list and `git diff main..HEAD`, and
compared against the page remote slice review tree `00649b29` (pass 5), the
headers-order follow-up review and the sprint review tree `a72a1261`.
**Author / reviewer**: implementation by GLM and the coordinator per the plan
amendments. Reviewer is an independent Claude microscope agent that authored
none of the F-249 code, plan or close-out edits.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

- What moved at integration. Every page function whose name holds `header`,
  `metadata` or `filter`, plus `closeModal`, `remoteLocalAction`,
  `checksNow`, `paintChecks`, `paintRemoteChecks` and `displayedImage`,
  compared between `00649b29` and HEAD and between `a72a1261` and HEAD. None
  moved. The close-out `remoteState` second-argument removal touches none of
  them, and `remoteHeadersRelease` keeps its call at the top of
  `remoteRelease`.
- The headers-order follow-up's three smells against HEAD. S1:
  `crates/ocelli-dicom/tests/metadata_rows.rs:3113` now calls
  `metadata_rows_json_parsed_with_recorded_order(&shuffled, true)`. S2:
  `serve.rs:12357` `headers_route_adds_no_notice_to_an_ascending_body` covers
  the body branch. S3: `docs/lld/dicom-ingest.md:313` to `:314` records that
  `/headers` by id keeps a prepared source's out-of-order notice. The
  `dicomweb.md` items it listed: the "are removed" narration and
  `remoteHeadersTrapped` are gone, and `remoteCanvasFault` now appears at
  `:269`.
- AC1 to AC5, AC8, AC12, AC15 to AC17 through the native and contract tests,
  executed now.
- AC6, AC7, AC9 to AC12 and AC18 through `metadata.mjs`, executed now.
- AC14: the decode module rebuilt this pass and its size compared with the
  record.
- AC13: the More, README and `use.html` sentences read against the tree.
- The close-out remote mask notice against the remote sheet: it is written
  to the cell's `corners.br` only, and the sheet functions read no corner.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `bin/ocelli.sh test ocelli-folder-viewer` | HEAD, default `target/` | now | 0. preview 163 passed, including `the_local_headers_sheet_resolves_no_tier_and_paints_text_by_kind`. lib 297, compare 18 |
| `bin/ocelli.sh wasm-decode` then `ls -l crates/ocelli-wasm/pkg-decode/ocelli_wasm_bg.wasm` | HEAD, release | now | 0. 2,410,896 bytes, equal to `ci/wasm-decode-size.json` `bytes`. The note's 206,661 is 2,410,896 minus F-202's 2,204,235 |
| `node examples/folder-viewer/tests/browser/metadata.mjs` | HEAD, wasm, decode wasm and core rebuilt this pass | now | 0. main 82 rows, deep64 90, cap 4097, remote 82 rows with parse count 1 after two opens, refusals wrong-uid, InvalidValue, wrong-uid, wrong-uid, wrong-uid, not-staged, not-image, traps armed with spawns 0 then 1 |
| `F202_VIEWER_BINARY=<release> node .../remote-display.mjs` | HEAD | now | 0. The remote display the sheet reads from still stages and draws |
| `npx vitest run examples/folder-viewer/src` | HEAD | now | 0. 8 files, 533 tests |
| `cargo test -p ocelli-dicom`, `conformance.mjs`, `gate viewer-browser` | not run this pass | prior receipts only, on earlier trees | the crate's metadata sources are unchanged by the close-out, but no HEAD receipt exists |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

- `more.html:178`, the F-249 row: every element, depth indent, VM, private
  creators, character set notices, visible caps, filter navigation, and the
  remote rows from the kept parse with no refetch. Each matches an observation
  above (parse count 1, the 4097-row cap, the remote refusals).
- `more.html:495` to `:496` and `:526`: the five columns, the 4096-row,
  1024-character and 64-level caps, the filter keys, and "paints the same rows
  with WebGPU and WebGL2 taken away", which `metadata.mjs` observes with
  `getContext` refusing `webgl2` and `webgpu` and `navigator.gpu` undefined.
- `README.md:557` to `:590`, item 8: the remote sentences (staged rows, the
  Checks sentence, the hidden badge, the display-again sentence) match the
  page and the suite.
- `use.html:627` and `:667`: the row walker's API and the statement that the
  video and decode modules link `ocelli-dicom` but do not expose the
  conformance report.
- No story ID in product copy in these rows.

## Limitations and handoff

- `cargo test -p ocelli-dicom` and `conformance.mjs` were not rerun here, see
  Evidence. The closing `gate --sprint` owns them.
- The shared build lock was removed by hand once during this pass, see the
  F-280 final-tree record.
- Next owner: completion may proceed on this review.
