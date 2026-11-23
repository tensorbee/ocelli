# F-250, Metadata comparison and copy in the showcase

**Status**: approved
**Epic ref**: E38.45
**Sprint**: S48
**Estimate**: 2w

This plan replaces the earlier generic draft in full. It is written against
the tree at `0f6e4558` (`S48, open the sprint and move the S47 carried
stories into it`), the approved F-202 design (`.claude/plans/F-202-design.md`
including its round-four lead amendment) and the integrated F-245 viewer.
Every tree fact below was checked with a command in this session, and the
command is named where it matters.

## Lead amendment after design round 1

The coordinator completes the recovered round-2 rulings against F-249's
concrete row contract. Its metadata_element_text helper was removed, so
this plan consumes row data instead. F-249 alone owns Headers on remote
frames. F-250's dependency on F-202 is indirect through F-249, not a new
Headers gate. Every synthetic Part10 element has legal even-length padding.

## Lead amendment, binding to F-249's parsed walk, 2026-11-21

F-249's slice 1 review moved this plan's binding to F-249's parsed walk,
because an object carries no record of the order its elements were read in.
compare_json, the only public entry, parses each side with `parse_part10` and
passes `metadata_rows_parsed` of each parse to compare_rows, so an
out-of-order or repeated-tag stream yields its notice row, the one with an
empty tag before the data set's first row, and the comparison is refused as
Incomplete like any other notice. compare_rows takes each side's rows beside
its object, the rows to compare and the object for the original-value lookup
clipped and bulk rows need, with the signature given under "Concrete internal
entry" below. Its unit tests build the rows with `metadata_rows` over an
in-memory object, which holds no read order and so is never out of order.
F-249's `metadata_rows_json_parsed`, `metadata_rows_parsed_with_pixel_lengths`
and `metadata_rows_json_parsed_with_pixel_lengths` complete the functions
item 1 of F-249's "What F-250 binds to" names. The Incomplete refusal is on
any row of kind `notice`, at any path, and the earlier wording "unapplied
charset notice" and "charset Notice" below is edited to say so. The
signature, the refusal wording and the unit tests' inputs are the three
changes, edited in place below.

## Lead amendment after slice 1 implementation, 2026-11-21

Rulings on the questions slice 1 raised, recorded by the coordinator.

- The wire row carries tag, name, result, a and b, as the concrete example
  shows. The sentence that the name and creator cells come from the aligned
  MetadataRow names the source of those values and adds no wire field.
- Pixel Data present on one side only is not compared: the result is null
  and the present side shows its byte-count note.
- Clipped and bulk full-value equality applies the same trailing pad rule
  as the row text of that VR, so a pad-only difference past the cap is
  equal and a leading space still counts.
- A sequence parent never reads equal over pixels it did not compare. A
  nested Pixel Data held by one side only is a presence difference, so the
  parent is changed. Held by both, it is not compared, so an otherwise
  equal parent has a null result, and a differing sibling still makes the
  parent changed.
- The route reads each side through `viewer.metadata_reader`, with
  `busy_reply()` on its error, exactly as `/headers` does since F-241,
  not through `file_bytes`, so a posted video that has since been prepared
  as a video source is compared through its metadata Part 10 rather than
  answered 410 while it is still held. This supersedes the plan's
  `file_bytes` wording in the route paragraph and Approach step 3. A
  prepared side's Pixel Data row is never compared, and a top-level Pixel
  Data held by one side only is not compared, so no false change follows.
  The Incomplete refusal's code is `compare-incomplete`, distinct from the
  malformed-body code `compare`.
- Preparing a video source rewrites its metadata in ascending tag order,
  which drops F-249's out-of-order notice. So `PreparedFolderVideo::prepare`
  records the parse's `tags_out_of_order()` before the rewrite, the
  metadata reader exposes it, and the route refuses `compare-incomplete`
  when either side carries it. The same id answers the same before and
  after preparation. This touches F-241's `video_source.rs` and `held.rs`
  by one stored flag and one accessor. `/headers` and `/inspect` on a
  prepared source lose the same notice today, which is recorded as an
  F-249 follow-up rather than widened into this story. One known window
  is accepted: when the original walk reaches the 4096-row cap only because
  of its Pixel Data row, the posted form shows the row-cap marker and is
  refused, while the prepared form, which has no Pixel Data, walks under
  the cap and compares. Nothing wrong is published in either form, Pixel
  Data is never compared, and `/headers` shows the same marker difference.
- A creator reserved more than once in one container, legal under PS3.5
  7.8.1 and shown by F-249 with no notice, keys like a creator-less block:
  its declarations and data elements keep their raw element as the slot,
  so they pair by raw address and an identical pair reads equal. This
  supersedes the slice 1 review pass 1 ruling that refused such a side as
  Incomplete, which refused legal files even against themselves. The
  Incomplete refusal stays limited to notices, caps and paths that cannot
  be resolved.
- Private sequences align by a canonical key that substitutes the creator
  at every private segment and keeps item ordinals, so children of private
  sequences at different raw addresses align. A row whose parent or path
  cannot be resolved refuses the comparison as Incomplete.

## Lead amendment after the page slice, 2026-11-21

Rulings on the page implementation's questions, recorded by the coordinator.

- The 410 retry re-ensures both sides as Approach step 4 says, because the
  route cannot name which side is gone. A side that was still held gets a
  new id in `filePosts` for the rest of the page, which is accepted.
- The Compare section is a `<details>` that starts collapsed, so the
  Headers table keeps its height and F-249's navigation checks hold.
- The comparison table is not filtered. The plan forbids changing the
  Headers filter, so "reusing the filter" is read as reusing the row data
  only.
- A remote side is another viewport's remote frame, offered as its own
  choice and refused by name with no request, because the sheet cannot open
  on a remote-owned viewport.
- AC9's "F-249 Headers continues to show remote metadata" is shown today as
  local Headers painting beside a remote frame elsewhere, and is re-run when
  F-249's remote Headers half lands.
- The status sentences and the Result column spellings (equal, changed,
  absent-a, absent-b, not compared) are fixed strings, and the copy
  controls are Copy tag, Copy A value, Copy B value and Copy comparison,
  whose TSV columns are path, result, A value and B value.

## Normative source, transcribed

### HLD section 7, rendering (`docs/hld/05-rendering.md`)

```text
Two capability tiers, one codebase. Tier A is WebGPU: compute shaders,
storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's
downlevel profile: fragment shaders only, no compute, no storage buffers, a
conservative 3D-texture floor of 256. Every feature declares the tier it
needs; the tier resolves once at startup.
```


Deviation D-07 (`docs/hld/DEVIATIONS.md`) adds tier C and its generalised
rule, transcribed from the D-07 row:

> **a feature that cannot run on the resolved tier reports unavailable, and
> never silently produces a different answer.**

### HLD section 26, performance rules (`docs/hld/23-performance-rules.md`)

> - No allocation in the render loop.
> - One queue.submit() per frame.
> - Prefer a uniform update to a texture update. Window/level is thirty-two
>   bytes, not a re-upload.
> - Batch pointer events into one command buffer per animation frame. Never
>   cross the boundary per event.
> - Measure with the benchmark harness before optimising anything. The
>   intuitions that work in JavaScript do not transfer.

### HLD section 4, crate layout (`docs/hld/03-architecture-and-crates.md`)

> | ocelli-dicom | Parsing, transfer-syntax dispatch, metadata model and providers | yes | yes |

### HLD section 5, the boundary contract (`docs/hld/04-boundary-and-data-path.md`)

```text
Three channels, and nothing else crosses.

5.1 Control — typed commands, downward
5.2 Bulk — raw bytes into linear memory, downward
5.3 Events — a ring buffer, upward
```


This story crosses none of them. The comparison is a native process route in
the folder viewer's own backend, beside `/headers`, and the copy is a
browser clipboard call in the page. No pixel, no bulk body and no event ring
is touched.

### HLD Appendix B, parity surface (`docs/hld/B-parity-surface.md`)

The surface table names viewport types, tool classes, blend modes, VOI LUT
functions, transfer syntaxes, segmentation representations, core events and
adapters. `grep -in "metadata" docs/hld/B-parity-surface.md` finds one line,
the source line count `metadata 6,395`, which counts cornerstone's metadata
package. **There is no metadata comparison or copy row to cover.** D-11 pins
actual parity to cornerstone3D 5.8.2.

### cornerstone3D 5.8.2, read this session at
`tools/oracle/node_modules/@cornerstonejs/`

What 5.8.2 ships that this story builds beside:

- `@cornerstonejs/metadata` is version 5.8.2
  (`metadata/package.json`, version field, read this session). Its provider
  registry is `metadata/dist/esm/metaData.js`, whose `addProvider` inserts by
  priority into a `providers` array.
- `metadata/dist/esm/utilities/getNaturalizedField.js` reads one naturalised
  field by name, returning a default for undefined, null and out-of-range
  indices.
- `metadata/dist/esm/utilities/isEqual.js` re-exports from
  `@cornerstonejs/utils` `dist/esm/utilities/math/isEqual.js`, whose
  `DEFAULT_EPSILON = 1e-5` and `isEqual(v1, v2, tolerance)` compare numbers
  and number arrays within a tolerance and return `false` for every other
  type pair. This is a numeric geometry comparison, not a metadata equality
  rule, and this plan does not adopt it as one.

What 5.8.2 does not ship: `find` over `core/dist/esm` and
`tools/dist/esm` for `*compar*`, `*diff*` and `clipboard` names no comparison
workflow, no diff view and no clipboard feature (run this session, no
matches). **The floor for this story is therefore the metadata model and its
accessors, and the compare and copy workflow itself is the story's own
contribution.** There is no reference behaviour to match or exceed, only the
standing rule that a departure be measurably better, which here means stated
rather than measured against a nonexistent incumbent.

### PS3.5 6.2 and the retained spelling, as the tree holds it

`crates/ocelli-dicom/src/metadata.rs:243` to `:265` is `semantic_text`, whose
doc comment states the rule and whose body implements it. Transcribed from
the source:

```rust
/// Produce the PS3.5 section 6.2 semantic view of retained text.
///
/// The source spelling remains unchanged. VRs that declare leading space
/// insignificant trim it. ST, LT, UT, and other trailing-pad-only VRs
/// retain leading spaces while dropping only their legal trailing pad.
```

with the VR arms `AE | CS | DS | IS | LO | PN | SH` trimmed both ends,
`UI` trimmed of trailing NUL, and every other VR trimmed of trailing spaces.
`docs/lld/dicom-ingest.md:206` to `:215` states the same rule. PS3.5 6.2
itself is not readable in this session beyond these transcriptions, and this
plan says so rather than quoting a section it did not read.

### PS3.18 F.2.2 and F.2.5 carriers, as the tree holds them

`crates/ocelli-dicom/src/metadata.rs:192` to `:223`: `bulk_data_uri` refuses
a VR PS3.18 F.2.2 does not permit for BulkDataURI, `inline_binary` refuses a
VR PS3.18 F.2.2 does not permit for InlineBinary, and a present empty
attribute is `MetadataValue::Empty` per PS3.18 F.2.5. `docs/lld/dicom-ingest.md:222`
to `:234` states the same. The constructors enforce the carrier VR sets.

### The landed transport this story extends (facts checked this session)

- `headers_json` is at `examples/folder-viewer/src/preview.rs:4104`, and its
  doc comment says pixel data is reported as a byte count and the caller
  must not write the JSON to a log.
- `push_dataset` is at `preview.rs:4220`, stops nested descent at depth 6
  (`preview.rs:4239`) and prefixes items 0-based as
  `format!("{shown}[{index}].")` (`preview.rs:4246`).
- The caps are `MAX_HEADER_ROWS: usize = 4096` (`preview.rs:139`),
  `VALUE_CAP: usize = 1024` (`preview.rs:140`) and
  `BULK_TEXT_CAP: usize = 64` (`preview.rs:141`). `clip_text`
  (`preview.rs:4306`) appends `" [truncated]"`, and `capped`
  (`preview.rs:4280`) pushes one row whose value is
  `"further elements omitted"`.
- `dataset_text` (`preview.rs:4328`) returns `pixel_note` for Pixel Data,
  `"{count} items"` for SQ, the bulk byte note for OB, OW, OF, OD, OL, OV
  and UN over 64 bytes, and otherwise `element.to_str()`.
- `project_elements` (`preview.rs:2104` to `:2126`) skips `PIXEL_DATA` and
  `PixelSequence`, so the typed projection succeeds on encapsulated files
  with pixel data absent from the set.
- `parse_part10` is `crates/ocelli-dicom/src/parse.rs:244`. dicom-object
  0.10.0's `put_element` (`mem.rs:1033`) inserts into a `BTreeMap`, so a
  parsed data set holds at most one element per tag per level.
- The route dispatch arm is `("POST", "/headers")` at
  `examples/folder-viewer/src/serve.rs:572` to `:576`, followed by
  `retire_request_body(charge, request.body)`. `headers_route` is at
  `serve.rs:2267` and calls `held_or_body_json` (`serve.rs:2275`), which
  answers `400` with `X-Ocelli-Error: header` for an id and a body
  together, `gone()` (`serve.rs:2519`, status 410,
  `X-Ocelli-Error: file-gone`) for an unknown id, and `error_reply`
  (`serve.rs:2514`) for a `PreviewError`. `viewer.file_bytes` is at
  `examples/folder-viewer/src/held.rs:1585` over the `Held::File` LRU entry.
- `FileId` is `held.rs:114` to `:141`: `<generation>.<serial>` in lowercase
  hex, parsed by `FileId::parse` which refuses a leading `+` and a leading
  zero, and rendered by `header_value`.
- The page binds `openHeaders` to `#headers` at `page.html:1831`, and
  `openHeaders` is at `page.html:7051`: it takes
  `currentImage(activeViewport())`, bumps `headerToken`
  (`page.html:1341`), opens `#modal`, sets `checks.sheet = file`, and after
  every await re-checks `token !== headerToken` before writing.
  `sendHeaders` (`page.html:2137`) posts by id through the
  `X-Ocelli-File` header with an empty body, `postHeaders`
  (`page.html:2148`) re-ensures the file once on 410, and `ensureFile`
  (`page.html:2072`) returns the held id from `filePosts` without a second
  post. `closeModal` sets
  `modal.hidden = true`, bumps `headerToken` and clears `checks.sheet`.
- The sheet DOM is `page.html:958` to `:984`: `#modal` with `#sheet`, a
  `Checks` section with `#checks-rows`, the `#filter` input and the
  `#header-rows` table body. `paintHeaderRows` is at `page.html:7108` and
  `showHeaderMessage` at `page.html:7098`, and both write with
  `textContent`, never HTML.
- The series structures are `seriesList` and `seriesByKey`
  (`page.html:1237` to `:1238`), built by `groupSeries`
  (`page.html:2650` onward), sorted per instance by instance number, file
  name and frame (`page.html:2688`), and `allImages` is at
  `page.html:6570`. `currentImage` is at `page.html:2951`.
  `closeModal` is at `page.html:7127`.
- `remoteRelease` is at `page.html:1551` (F-245 landed it) and
  `remoteState` writes `#remote-state`. The landed remote status sentence
  is written by `remoteFetchInstance` at `page.html:1676`.
  `grep -c "remoteDisplayed" examples/folder-viewer/src/page.html` prints 0
  this session: the field is F-202's, not the tree's.
- The CSP is `configured_main_policy` (`examples/folder-viewer/src/csp.rs:35`
  to `:56`): `default-src 'none'`, `script-src 'self'` plus inline hashes,
  `style-src 'self'`, `img-src 'self' data:`, `connect-src 'self'`,
  `base-uri 'none'`, `form-action 'none'`, `frame-ancestors 'none'`. No
  clipboard policy exists in the tree:
  `grep -rn clipboard examples packages --include="*.html" --include="*.ts" --include="*.mjs" --include="*.rs"`
  prints nothing this session. The viewer serves from localhost, a secure
  context, so `navigator.clipboard` exists and same-origin
  `clipboard-write` is the permission policy default.

### The review this plan must satisfy

`.claude/reviews/F-248-F-249-F-250-draft-working-pass-1.md` records, for
F-250: clipboard proof requires actual copied content, not a resolved
Promise or status alone. A write already issued cannot be revoked through a
post-resolution generation check. Intent snapshot, dispatch and
changed-selection semantics are settled by the recovered round-2 rulings. **No equality policy is
inferred from PartialEq.** Real intended local display and user copy are
allowed, synthetic evidence is required, and no real values reach logs,
prompts, errors or telemetry.

## What the specification does not cover

The HLD names ocelli-dicom's metadata model and the parity surface's source
counts. Neither the HLD nor Appendix B specifies a comparison or copy
workflow, so every shape below is this plan's decision, made and named:

- The comparison's home, wire shape, result vocabulary and row order.
- The row-policy comparator over actual parsed objects and F-249 rows
  and the walk that feeds it. The compared text, full-value exception, float behavior, TSV format and
  clipped-copy rule are settled in the rule below. The policies the transport forces are stated as settled
  under the rule's shape in Scope.
- The picker's scope, the copy targets, the file meta exclusion and the
  pixel-data row treatment.
- The remote-frame refusal, which waits on F-202's landed field.
- Present-empty rendering follows F-249's frozen MetadataRow contract,
  implemented before this story starts.

No new deviation is needed and none is declared.

## Problem and reproducer

At source tree `0f6e4558`, open the folder viewer on a folder with at least
two instances and press the Headers button (`#headers`,
`page.html:808`). The sheet shows one instance's rows and the Checks
section. There is no way to compare two instances and no way to copy a tag,
a value or a comparison: the More row at
`examples/folder-viewer/src/more.html:179` reads

> Metadata compare and copy | Host application workflow | Metadata
> foundations built | Not yet. No compare or copy workflow | S48: F-250

and the metadata section at `more.html:484` to `:506` names comparison and
copy as remaining. The allocation note for F-250
(`docs/sprints/allocation.json`, F-250 story, read this session) says
"F-205 compare/copy remainder. Tests use synthetic values only and exercise
denied clipboard." The story is the showcase workflow on the metadata
foundations F-249 lands.

Expected after this story: the Headers sheet has a Compare section with two
selections, a merged result table under the row policy, and copy controls
that write real clipboard text with an honest status line.

## Scope, API and compatibility

The picker lists one entry per distinct held File, filename and optional
frame-count label, never one per frame. An unheld side (X-Ocelli-Held:0)
refuses with compare-unheld and its fixed sentence, without echoing values.
On410 re-ensure both selected files once, because the route does not identify
which side retired. A changed file refuses FILE_CHANGED. The route remains
id-only and does not silently fall back to uploading bodies in compare JSON.

compare_json's doc contract says the JSON must not be logged. Capture console
and pageerror in compare.mjs and assert no planted metadata sentinels occur.
Rust refusal body tests likewise assert no sentinel is included. Add AC10
for these controls. README and More state that Copy deliberately places
patient attributes on the system clipboard, readable by other applications,
only on user click. This is product behavior, not a log permission.


### In scope

- A new native route `POST /metadata/compare` beside `/headers`, comparing
  two held Part 10 files by id.
- A new module `examples/folder-viewer/src/compare.rs` with the comparison
  builder and the named equality rule, re-exported from `lib.rs`.
- A Compare section in the existing Headers sheet with two selections, a
  result table and copy controls.
- Copy of a tag path, a selected side's value and the whole comparison
  through `navigator.clipboard.writeText`, with success, denial and
  unavailable sentences that never echo a value.
- The refusal, retry and token lifecycle of the compare fetch.
- The remote-frame refusal, written against F-202's approved design and
  landed when its field lands.
- Tests and the user-facing documents.

### Explicit non-goals

- **No remote or staged instance comparison.** Under F-202's approved
  design, `takeStagedInstance` consumes the staged body and the page holds
  no copy (`F-202-design.md:655` to `:659`, transcribed this session), so
  the native route cannot reach a staged instance's bytes. Adding a compare
  command to the worker protocol would be its own reviewed change to HLD
  section 24's protocol. The compare UI names remote instances unavailable
  by that reason.
- No per-frame resolved-attribute comparison. The shared per-frame
  resolvers of F-202's Scope item 9 resolve the attributes the draw uses.
  This story compares stored data sets and creates no second resolver copy.
- No `@ocelli/core` export beyond the folder viewer's own crate. A compare
  API in the package would be a public export with one caller.
- No editing, no annotations, no pixel-value comparison. The oracle's
  comparator owns pixel differences.
- No cross-folder comparison. One folder is open at a time in the page
  (`readFolder` replaces the series list, `page.html:2563`).
- No per-element uncapped copy route. Copy uses the displayed clipped text, as specified below.
- No change to `headers_json`, `conformance_json`, the Checks section, the
  filter or the existing table beyond adding a sibling section.

### Concrete signatures

- `pub fn compare_json(a: &[u8], b: &[u8]) -> Result<String, CompareError>`
  in `examples/folder-viewer/src/compare.rs`, re-exported by `lib.rs`
  beside `headers_json`. It parses both sides with `parse_part10`, walks
  both data sets in tag order, and returns the row JSON. CompareError::Parse(PreviewError) preserves parse refusal. Add
  CompareError::Incomplete for a row/depth cap or any row of kind notice.
  The route maps that to400 compare-incomplete with a fixed reason, no
  metadata values. Re-export CompareError beside compare_json in lib.rs.
  No PreviewError behavior or variant changes are needed.
- The route arm `("POST", "/metadata/compare")` in `serve.rs` dispatching
  to a `compare_route(viewer, &request)`:
  - The request body is JSON `{"a": "<gen>.<serial>", "b": "<gen>.<serial>"}`.
    Both fields are required and each must parse with `FileId::parse`.
    Anything else is `text_reply(400, Some("compare"), ...)` with a fixed
    sentence that names no value.
  - Each id resolves through `viewer.file_bytes`. An id the process no
    longer holds is `gone()`.
  - A side that is not Part 10 is `error_reply(PreviewError::NotPart10)`,
    the same code and sentence the headers route gives.
  - The reply is `bare(200, "application/json; charset=utf-8", rows)`.
- The row wire shape, an array in ascending tag order, sequence items
  inlined depth-first with the existing `prefix[index].` path spelling:

```json
[
  {
    "tag": "(0008,0080)",
    "name": "InstitutionName",
    "result": "absent-b",
    "a": {
      "vr": "LO",
      "value": "A"
    },
    "b": null
  },
  {
    "tag": "(0008,0090)",
    "name": "ReferringPhysicianName",
    "result": "equal",
    "a": {
      "vr": "PN",
      "value": ""
    },
    "b": {
      "vr": "PN",
      "value": ""
    }
  },
  {
    "tag": "(0028,1050)",
    "name": "WindowCenter",
    "result": "changed",
    "a": {
      "vr": "DS",
      "value": "40"
    },
    "b": {
      "vr": "DS",
      "value": "60"
    }
  },
  {
    "tag": "(7FE0,0010)",
    "name": "PixelData",
    "result": null,
    "a": {
      "vr": "OB",
      "value": "24576 bytes"
    },
    "b": {
      "vr": "OB",
      "value": "24576 bytes"
    }
  }
]
```

The name and creator cells come directly from the aligned F-249
MetadataRow, never a fresh dictionary lookup on the raw tag. This preserves
private keyword/creator semantics and the odd-group exclusions.

### The equality rule and F-249 contract

When canonical private keys match but raw addresses differ, display the
left/A raw path as the row's tag and preserve each side's raw path for
original-value lookup. A B-only row displays B's raw path. Swapping A/B may
change that displayed raw address but never the canonical result. Add the
swapped-private-reservation fixture assertions for both orders.


Concrete internal entry: compare_rows(a_rows:&[MetadataRow],
a:&DefaultDicomObject, b_rows:&[MetadataRow],
b:&DefaultDicomObject)->Result<Vec<CompareRow>,CompareError> in compare.rs.
compare_json passes F-249's metadata_rows_parsed of each parse as the rows
and the parse's object beside it. compare_rows indexes those rows by the
frozen canonical key (including creator substitutions at private path
segments). Indexing existing rows is not another metadata projection.
Store each row's original object path beside its canonical key so clipped
and bulk equality can locate the actual original value without formatting
it again. The public compare_json parses and calls this entry.

If either walker yields RowCap, DepthCap or any row of kind Notice, refuse the whole
comparison as Incomplete. Headers remains available with its disclosure,
but this story never reports equal or absent from an incomplete side.
The comparison table stays clear and Copy disabled. Parent SQ results are
computed bottom-up from item count and aligned descendant results under
this same trimmed-text/private-key policy. Do not use raw typed object
equality for a sequence parent whose children use different semantics.
Any absent/changed descendant or different item count makes the parent
changed. A sequence with all aligned equal descendants is equal.


Consume F-249's MetadataRow, the parsed walk metadata_rows_parsed, which
compare_json calls on each parse, metadata_rows over in-memory objects for
compare_rows' unit tests only, public caps, kind/clipped/bulk flags, frozen
0-based paths, private keys and notice rows. metadata_element_text was dropped by F-249 as redundant
and is not a dependency. Reuse one walker, never a second projection or the
old capped(Vec<HeaderRow>) helper. Render a separate comparison table,
reusing row data and filter, not the five-column paintHeaderRows painter.

Ordinary rows compare VR, VM and the trimmed text shipped in the cells.
Trailing pad/NUL trim follows F-249:400-space versus400 is equal when built
in memory, while legal parsed DS40 versus40.0 is changed, with no numeric
DS/IS equivalence. A two-byte pad-only PN is VM1 with empty displayed text
and differs from VM0 present-empty. Missing rows differ from present-empty.
Clipped and bulk rows compare their full dicom-object stored values, so an
LT differing after character1024 and same-length OB>64 differing at one byte
read changed even when their cell texts match. These are explicit controls,
not a claim that a text diff cannot distinguish absent and present-empty.

Two stored forms that decode to one shown text with no notice compare
equal. F-249's plan records the known cases after its review pass 9: under
GB2312, GBK and GB18030 the pair A3A0 and A1A1 both show U+3000. Under ISO
2022 IR 87,
the ten extension cells that encode again into rows 1 to 84 show the same
text as their JIS X 0208 cell, nine in NEC row 13 such as 2D70 and 2262,
both U+2252, and IBM 7C7B and 224C, both U+FFE2. Under ISO 2022 IR 87,
after F-249's review pass 10, `ESC $ @` 1978 text is read with the 1983
index, so every `ESC $ @` cell shows as the same `ESC $ B` cell does, the 22
swapped pairs such as 3033 and the cells 1978 does not assign included, and
`ESC ( J` text is read as ASCII, so its 5C and 7E show as under ISO-IR 6.
After review pass 11, the JIS X 0212 cell `ESC $ ( D` 2237 and `ESC $ B`
2141 both show U+FF5E.
F-250 compares each such pair equal, and does not add a check of its own.

Private payload keys are(group,creator,element&0xff), with creator-less
block identity retained per F-249. Private Creator declarations themselves
key by(group,their own value). Swapped reservations match. A VR mismatch,
including implicit UN versus explicit VR, is changed with both VRs shown.
Sequence items align by0-based position. Unknown/non-exhaustive PrimitiveValue forms are not comparable, never
equal. MetadataValue carriers and WithNullSlots cannot arise from Part10
and are not compare_json runtime coverage. Ordinary floating values use the
shown text rule. Full clipped/bulk values use dicom-object element-value
equality as F-249 contract4 requires. For F32/F64 this is the locked
PrimitiveValue vector equality: NaN is unequal even to the same payload,
and signed zeros are equal. Explicit full-value tests pin those outcomes,
distinct from ordinary shown-text equality, with no numeric tolerance or
bit-equality exception.

Pixel Data(7FE0,0010), Float Pixel Data(7FE0,0008) and Double Float Pixel
Data(7FE0,0009) follow F-249's emptied-with-recorded-length rule and are
reported as not compared. Depth64 and row4096 caps and notice/marker rows
are inherited. Do not compare/copy cap or notice rows as data elements.

Copy uses the displayed text, including any truncation or byte note, never
hidden bulk bytes. TSV columns are path,result,Avalue,Bvalue with an A/B
file-name header. Escape backslash first as double backslash, then tab,CR,LF
as literal backslash-t,backslash-r,backslash-n. Read-back tests plant each.
Copies occur only on an explicit user click. A clipboard write already
issued cannot be revoked by changing the selection. Its stale completion
may not update current status.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Headers sheet Compare section (`page.html`, new section in `#sheet`) | `POST /metadata/compare` served by `compare_route` (`serve.rs`), built by `compare_json` (`src/compare.rs`) | Compare token and two selection identities; refusals clear the table and disable Copy | `#compare-rows` result table and `#compare-status` |
| compare_json | parse_part10 and F-249 MetadataRow walker, original dicom-object values for clipped/bulk | Frozen paths/private keys/caps and text/VR/VM comparison | Row JSON, never logged |
| Copy controls | `navigator.clipboard.writeText` in the page | Intent snapshot at dispatch, token check before the status write, no revocation | Clipboard text and the status line |
| More matrix row and metadata section (`more.html:179`, `:484` to `:506`) | The landed behaviour | Limits named, no remote claim | Updated rows and section |
| README item 8 (`README.md:502` onward) | The landed behaviour | The Headers paragraph gains compare and copy | Updated README |
| Existing Headers and Checks | F-249 row data, sheet and painter | F-250 uses its own comparison table and retains their behavior | Existing suites stay green |

Units, rounding, selection and state ownership: row order and path spelling
are the transport's (`push_dataset`, `preview.rs:4220` to `:4251`), value
clipping is `clip_text`, result selection is the named equality rule, and
state transitions belong to the compare token and the two selection
identities.

## State transitions and invariants

A selection change synchronously clears rows and disables Copy before
fetching. Viewport source change invalidates the compare token and drops
pending replies. Folder replacement invalidates File selections, aborts
pending requests and clears rows/Copy. Reopen uses the newly selected file.


| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Sheet open, A and B both set | Selection changed, or sheet file changed | Compare fetch with both ids under a new compare token; on 200 the table repaints | A fetch failure, a 400 or a 410 after the one retry writes the fixed sentence to `#compare-status` and the table is cleared and all Copy controls stay disabled until the new pair's200 paints |
| Compare fetch pending | Either selection changes, or the sheet closes or reopens | Token bumped, the late reply is dropped after every await | No partial table, no value from the dropped reply reaches the DOM |
| Copy control clicked | The control's captured text | One `writeText` issued with the captured text | No clipboard (`undefined`): the unavailable sentence. Rejected promise: the denial sentence, and nothing claims success |
| `writeText` pending | Selection or token changes | The write is not revoked. The status write is skipped by the token check | A post-resolution generation check never claims to un-copy a write (draft review, pass 1) |
| Remote side requested | Compare action | Named compare-only refusal, no compare fetch | F-249 still owns Headers and may open remote metadata |
| Same file selected as A and B | Compare fetch | The duplicate file selection is not offered | One picker entry per distinct held File, labelled by file name plus frame count for a multiframe. A changed file is refused with FILE_CHANGED through ensureFile/changedError, not assigned a new id |

Invariants spanning consumers: both tables show the same F-249 row value.
Ordinary equality is VR,VM and that trimmed text. Only clipped/bulk values
use original stored-value comparison. A walk with a row cap, depth cap or
any notice row refuses before any result or Copy target is published. The status line never carries a value,
because a refused or copied value is arbitrary text of unknown origin, the
rule the page states at `page.html:1043` to `:1045`.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| The comparison reply | The page's compare state under `compareToken` | The token, not the reply object's identity | The `#compare-rows` repaint | A dropped reply changes nothing. A repeated identical fetch repaints the same rows |
| The two selection identities | `#compare-a` and `#compare-b`, resolved to ids at fetch time through `ensureFile` | The selection, resolved per fetch | The fetch dispatch | A forgotten file is re-ensured once on 410, per `postHeaders` (`page.html:2148` to `:2156`), then refused by name |
| Clipboard text | `navigator.clipboard.writeText` | The captured string at dispatch | The promise's resolve | Rejection writes the denial sentence. An identical repeated click issues one write per click and copies the same text. The write is never revoked |
| Held file bytes | `viewer.file_bytes` (`held.rs:1585`) | `FileId` generation and serial (`held.rs:114`) | The route's borrow for the request | An id whose bytes retired is 410 `file-gone` |
| The equality rule and the row builder | `src/compare.rs`, pure functions | Source identity | The route reply | A rule mutation is caught by the fixture of AC1, which is written first |

There is no browser or device setter on the compare path and no side effect
before the clipboard commit. The one external write is the clipboard, whose
commit point is the resolved promise and which is documented as
irrevocable. Cached output: none. The comparison is not cached, and each
selection change refetches, following the sheet's own `headerToken`
machinery (`page.html:7051` to `:7089`).

## Numbered acceptance inventory

AC11: a side answered X-Ocelli-Held:0 refuses compare-unheld before fetch.
A changed selected file refuses FILE_CHANGED. For410, invalidate both held
ids and re-ensure both exactly once, then compare with the fresh pair.
A repeated410 refuses with rows clear and Copy disabled. Test both sides
retiring together, and neither side's old id reused, through the real page
and handle_connection_with. Fixed errors contain no sentinel values.

AC12: a row cap, depth cap or any notice row on either side, different-length
values beyond a cap included, refuses compare-incomplete, with no equal/absent rows
or clipboard target. Positive control: complete supported-charset trees
compare normally. SQ parent aggregation is equal for children differing only
by legal trailing padding or swapped private reservations, and changed for
one changed child/item count. These are Rust and browser cases where parsing
permits the shape, with in-memory rows for unreachable parser depth cases.
Four Part 10 pairs go through compare_json, each asserted compare-incomplete
with no equal or absent rows and no clipboard target: an out-of-order stream
whose empty-tag notice row is the only notice, a nested declaration that
leaks past its item, an earlier-text DICOMDIR whose record text was decoded
before its top-level declaration, and an element holding a byte the set in
force cannot decode, F-249 review pass 7's S3. The mutation "compare_json
uses `metadata_rows(object)`" must turn the out-of-order pair red.


AC10: browser compare.mjs captures console and pageerror across success,
refusal and clipboard denial and rejects every planted metadata sentinel
in those surfaces. Rust route refusal-body tests reject the same sentinels.
The compare_json no-log doc contract and README/More clipboard disclosure
are checked before review. This acceptance rejects diagnostic logging of
row objects/envelopes and a denial sentence containing copied attributes.


| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | Two synthetic CT instances in one temporary folder, A and B, planted so that Modality is equal, Window Center 40 versus 60 is changed, Institution Name present in A and absent in B is absent-b, Referring Physician's Name present empty in both is equal and rendered as present-empty on both sides, Pixel Spacing `0.7\0.5` versus `0.7\0.6` is changed, Window Width DS400 plus one trailing pad versus DS400 plus three trailing pads (4 versus6 encoded bytes) is equal under the trimmed-text rule. Parsed fixtures use legal even-length spellings,400-space versus400-three-spaces, and no unpadded odd DS passes parse_part10, a two-item versus one-item Referenced Study Sequence marks the sequence changed, its second item's rows absent-b, and its first item's changed child row carries the path `(0008,1110)[0].(0008,1150)`. Also plant LT differing after character1024, same-length OB66 differing at one byte, and two private creators in swapped blocks reading equal. Swap A/B and assert absent-a/absent-b reverse while equal/changed remain. Pixel Data shows both byte counts with result `not compared` | Browser `compare.mjs` case asserting each planted row's result cell, both side cells and the path spelling, plus the Rust fixture of the Tests section asserting the same rows from `compare_json` over hand-built bytes, with the derivation in a comment. The rule's float arm is pinned by the unit test row of the Tests table with its own mutation case | A diff of clipped header text falsely calls the LT/OB rows equal. Header rows can distinguish present-empty from absent, and those rows are separate lifecycle controls, not the discriminator against clipping | Implementation, then integrated browser |
| AC2 | With `clipboard-read` and `clipboard-write` granted to the context, click Copy tag, Copy A value, Copy B value and Copy comparison on a selected row. After each, `navigator.clipboard.readText()` returns the exact expected text and `#compare-status` reads the success sentence | `compare.mjs` with `context.grantPermissions`, reading the real clipboard after each write | A status-only claim, a stubbed `navigator.clipboard`, or a copy of a value other than the held text, each caught by the read-back assertion | Integrated browser |
| AC3 | (a) With the compare reply held by route interception, switch B to another instance: the late reply never paints and the new selection's rows do. (b) Change B with reply held, click disabled Copy comparison and read back unchanged clipboard sentinel. Then issue a copy, change a selection, then resolve the write: the copied text stands, and the stale path writes no status. (c) With no clipboard permission granted, `writeText` without user activation rejects: the status names the denial and nothing claims success. The test sets denial explicitly through CDP before its click. Always deny clipboard-write explicitly through CDP Browser.setPermission for the denial case. Hold writeText via a deferred call-through wrapper, never a resolved stub | `compare.mjs` interception, evaluate and permission cases over the real served page | A fetch without a token check that paints A's rows into B's sheet, a post-resolution check that claims to revoke the write, or a status line that reads Copied on a rejected write | Integrated browser |
| AC4 | Close and reopen the sheet on another image: A re-defaults to the new file, B clears, no prior rows survive. Click one copy control twice: identical clipboard content, one write per click. Replace the folder: old File selections hit abortError, table clears and Copy disables. Change the viewport source while a compare fetch is pending: the reply is dropped | `compare.mjs` lifecycle case, with an init-script wrapper around `navigator.clipboard.writeText` that counts calls and calls through to the real API, plus the Rust route tests over the 400 and 410 shapes through the production handle_connection_with route entry in serve.rs, with the existing route-test setup | Compare state held in a global that survives `closeModal`, or listeners added per open so one click writes twice, caught by the call count | Integrated browser |
| AC5 | The headers table, the filter, the Checks section and sheet close behave exactly as before with the Compare section present, and the existing viewer-browser suites pass on the final source | `bin/ocelli.sh gate viewer-browser`, exit code read from the command | A compare section that breaks `paintHeaderRows`, the filter or `closeModal`, or a changed existing expectation | Integration |
| AC6 | Comparison and copy involve no rendering path. Tiers A, B and C each observe the same declared result, and tier C is refused nothing for lacking a GPU stack | The declared statement in More, the browser suite running on the test host's resolved tier, and a diff check that the story adds no tier, `Caps` or resolved-tier reference to `compare.rs` or to the Compare section of the page, so the comparison cannot reach a tier decision at all | A tier check that refuses compare on tier C, or a GPU-dependent gate on an attribute-only action, caught by the diff check and by the suite on any host whose tier resolves to C | Integration |
| AC7 | The More row at `more.html:179` and the metadata section at `more.html:484` to `:506` state the delivered workflow, its limits (locally held instances, the caps and markers, file meta excluded, Pixel Data shown as byte counts and not compared, remote instances unavailable), and README item 8 names compare and copy | Reading the three documents against the implemented behaviour, plus the page-source test at `examples/folder-viewer/tests/preview.rs:8440` staying green over the edited `more.html` | A row claiming remote comparison or library-only status passed off as viewer availability, caught by the read against the delivered limits | Integration and docs |
| AC8 | No new performance axis. The comparison runs on an explicit action, allocates nothing in a render loop, and no bench subject or budget changes | `git diff` over `tools/bench/subjects.json` and `ci/` showing no change, and the release build gate unaffected | An added instrument, a claimed unrun measurement, or a debug timing passed off as evidence | Build |
| AC9 | A remote side refuses comparison by name, while F-249 Headers continues to show remote metadata | compare.mjs over F-249's remote flow, no new Headers implementation | F-250 blocks Headers or compares the hidden local file under a remote frame | Integrated browser through F-249 |

Rows AC1 to AC4 name their fixtures as written first: the browser suite
plants the bytes, expects the results, and only then is the comparison
implemented, with the mutation step of `implement-feature.md` section 2
applied to the equality rule.

## Approach

The smallest implementation in the transcribed source, in build order.

1. **The rule, fixtures first.** Write `src/compare.rs` with the pure
   equality rule from the F-249 contract above, using row text/VR/VM for ordinary values and original dicom-object values only for clipped/bulk comparisons. The rule
   is a function this plan names, never a derived `PartialEq`, per the
   draft review. Write `tests/compare.rs` with the AC1 rows hand-computed
   and shown working in comments citing PS3.5 6.2 for the text rules and
   PS3.18 F.2.2 and F.2.5 for the carriers. Watch it fail.
2. **The walk.** `compare_json` parses both sides, walks both data sets in
   ascending tag order through a merged iteration, emits one row per tag
   with the path spelling of `push_dataset`, and computes each row's result
   from the selected row policy. Per-side text comes from F-249's MetadataRow value. The full-value comparator accesses the original element only for clipped or bulk equality, with no second text projection. Present Pixel Data emits the byte-count note
   with a null result. Sequence results aggregate the aligned descendant results bottom-up. A row cap, depth cap or any notice row refuses the comparison before publication. Watch the fixture pass, then mutate one
   comparison in the rule, watch the fixture go red, and revert.
3. **The route.** One dispatch arm and one `compare_route` in `serve.rs`,
   following `headers_route`'s shapes: the body JSON, `FileId::parse`, two
   `file_bytes` lookups, `gone()` and `error_reply` as transcribed, and
   `retire_request_body` after the reply, in the arm's exact pattern
   (`serve.rs:572` to `:576`).
4. **The page.** The Compare section in `#sheet`, the token, the two
   selections resolved through `ensureFile` at fetch time, the fetch with
   the `postHeaders-style retry re-ensuring both sides on one410, the table painted by
   `textContent` from the reply, the row selection, and the four copy
   controls with the intent snapshot and the token-checked status write.
   All sentences are fixed strings.
5. **Remote comparison only.** Refuse a remote comparison side by name,
   through F-249's landed remote source identity. Leave openHeaders and its
   remote metadata path alone. No direct F-202 Headers dependency is added.
6. **The suites.** `tests/browser/compare.mjs` following `conformance.mjs`'s
   pattern: write the synthetic folder, start the viewer with
   `OCELLI_PORT=0`, read the printed URL, run the cases, remove the folder.
   Register it in the `viewer-browser` arm before `launcher.mjs` and update
   the arm's description line at `bin/ocelli.sh:70`. No guard catalogue
   entry is required, because `scripts/guards/discover.py` does not scan
   `examples/`, as `catalogue.py`'s own `viewer-browser.aspect` entry
   records in its `silent` field.
7. **The documents.** `more.html` and `README.md`, per the documentation
   impact section, then the sweep for every name the story added.

### Rejected alternatives, recorded so they stay rejected

- **A page-side diff of two `/headers` replies.** Two fetches and a
  JavaScript comparison of clipped text. It can distinguish present-empty from absent, but compares clipped text that may both be
  truncated into equality, and it would be a second comparison
  implementation beside the typed one. Rejected.
- **A comparison in `ocelli-dicom`.** The equality policy is viewer policy
  reserved to the lead, and the text shapes are the transport's. Putting it
  in the crate would commit a public API to a policy the lead has not
  ruled. If a second consumer appears, extraction is its own reviewed
  change.
- **A worker-protocol compare command.** HLD section 24's protocol carries
  decode and render traffic. F-202's design does not add a metadata
  command, and adding one is a protocol change this story does not own.
- **A crate-level `MetadataSet` walk with its own text shapes.** A second
  text implementation beside the F-249 walker would let the compare view and
  the headers view disagree about the same element.

## Dependencies, write ownership and resources

### Declared dependencies

- **F-249** is a strict source and integration prerequisite. The engine
  imports its row types/walker/caps, private-path policy and notice kinds,
  and the page consumes its sheet/filter data. No engine half is built
  independently before that provider exists.
- F-202 is an indirect prerequisite through F-249. No second Headers gate
  or independent placement before F-249 is permitted.
- **F-245** (integrated at `ac962c64`): the sheet, the remote panel and
  the file-holding machinery this story extends are F-245's and are on the
  tree.

### Source-level dependencies, not written

`crates/ocelli-dicom/src/metadata.rs` (read only), `parse.rs` (read only),
`dicom-core`'s `Tag`, `VR` and `PrimitiveValue` (read only). No workspace
crate changes.

### The exact write set

1. `examples/folder-viewer/src/compare.rs`, new.
2. `examples/folder-viewer/src/lib.rs`, one `mod` and one `pub use`.
3. No preview.rs visibility widening is required: row data and public
   caps come from ocelli-dicom through F-249. compare.rs owns its private
   JSON escaper and CompareError mapping. Do not widen unnamed helpers.
4. `examples/folder-viewer/src/serve.rs`, one dispatch arm and one route
   function.
5. examples/folder-viewer/src/page.html, the Compare section, compare
   script and compare-only remote refusal after F-249.
6. `examples/folder-viewer/tests/compare.rs`, new.
7. `examples/folder-viewer/tests/browser/compare.mjs`, new.
8. `bin/ocelli.sh`, the suite registration and the description line.
9. `examples/folder-viewer/src/more.html`, the row and the section.
10. `README.md`, item 8.

### Files that cannot have concurrent writers

`serve.rs` and `page.html` are written by several S48 stories. F-249
rewrites the sheet's browser area, so F-250's page work is sequenced after
it. F-202 restructures `serve.rs` for the worker routes, so F-250's route
arm is an additive change that rebases cleanly but must not be written
concurrently with F-202's. `bin/ocelli.sh` is append-touched by every suite
story. The safe order is F-202, then F-249's completed remote flow, then F-250.

### Exclusive resources

The browser suites run serially in the `viewer-browser` arm. No GPU, no
adapter and no corpus is touched. The compare route allocates per request
in the native process and holds no frame slot: `held_or_body_json`'s
frame-slot concerns do not apply, and the route touches no held frame, the
property `dicom-ingest.md:297` to `:299` records for `/conformance` and
this route shares.

## Verification and evidence reuse

Focused checks while implementing, each with its exit code read from the
command itself:

```bash
bin/ocelli.sh check ocelli-folder-viewer
bin/ocelli.sh test  ocelli-folder-viewer
bin/ocelli.sh clippy ocelli-folder-viewer
bin/ocelli.sh gate viewer-browser
bin/ocelli.sh gate prose
npm run lint && npm run typecheck
```

The feature profile runs only on the final staged integration tree, after
the write-set is staged, per the staging rule in `AGENTS.md`. Evidence to
record: the compare.mjs run output with its case names, the Rust test
names and exits, the route refusal observations, and the `git diff` showing
`tools/bench/subjects.json` and `ci/` unchanged for AC8. What invalidates
evidence: any later edit to `compare.rs`, the route, the sheet section, the
equality rule, or the documents named in AC7, and any F-202 or F-249
landing that changes the sheet or the field AC9 keys on, which re-runs the
affected rows. A missing observation is recorded as missing, never passed.
The browser suite needs the Playwright Chromium of `tools/bench`, the
requirement the `viewer-browser` arm itself prints at `bin/ocelli.sh:240`
to `:242`.

## Boundary and tier

- wasm-bindgen: not touched.
- Pixels across the boundary: no. The comparison reads metadata in the
  native process and writes JSON text. No bulk body and no event ring
  entry is created.
- Render-loop allocation: none. The comparison runs on an explicit compare
  action, never inside a frame callback, and the copy builds its text once
  per click. No render-loop path is touched.
- unsafe: none. No new `unsafe` anywhere, and neither permitted file is
  touched.
- Tier A (WebGPU): full, in the trivial sense. The workflow is
  attribute-only and renderer-tier independent, so it runs and behaves
  identically. There is no GPU branch to declare.
- Tier B (WebGL2): full, same reason and same statement.
- Tier C (CPU): full, same reason and same statement. Tier C is never
  refused merely because GPU stack drawing is unavailable, the draft
  review's own wording, and the suite's host tier line names which tier
  resolved.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| unit | compare_rows over rows built with metadata_rows from in-memory DicomObject inputs, which carry no read order, beside those objects: trimmed text, VR/VM, present-empty/absent, clipped/bulk stored equality, private canonical paths, parent aggregation, incomplete refusal and non-exhaustive primitive refusal. Unsupported carriers stay model-unit evidence only, not compare_json coverage | compare.rs test module |
| fixture | The AC1 rows hand-computed from planted bytes, each citing PS3.5 6.2 for the text pad rules and PS3.18 F.2.2 and F.2.5 for the carriers, run through `compare_json` end to end, including the route's 400, 410 and not-Part-10 shapes through handle_connection_with, and AC12's four Part 10 pairs asserted Incomplete: the out-of-order stream whose empty-tag row is the only notice, the leaking nested declaration, the earlier-text DICOMDIR and the undecodable byte. The mutation "compare_json uses `metadata_rows(object)`" must turn the out-of-order pair red | `examples/folder-viewer/tests/compare.rs`, new |
| browser | AC1 to AC4, AC6 over the real served page with the real clipboard, the route intercepted for the held and failing cases | `examples/folder-viewer/tests/browser/compare.mjs`, new, registered in the `viewer-browser` arm |
| integration | The existing suites green on the final source (AC5) | `bin/ocelli.sh gate viewer-browser` |

The fixture's expected values are hand-derived before the code, in the
`implement-feature.md` section 2 order. The derivation to write into the
fixture comments:

```text
Planted A: DS WindowWidth400 plus one space,4 encoded bytes.
Planted B: DS WindowWidth400 plus three spaces,6 encoded bytes.
PS3.5 6.2 permits even-length trailing padding. Both displayed texts are400,
so the ordinary row is equal. DS40 against DS40.0 remains changed.
LT1025 characters plus one pad, differing at character1025: changed even
though both clipped cells show the same first1024 characters.
OB66 bytes, equal lengths and one differing byte: changed despite equal
66-byte notes. The latter two prove full stored-value comparison.
```

There is no pixel or geometry arithmetic in this story, so no oracle
comparison is required by HLD 27.2 R3. The comparison rule itself is the
arithmetic the fixture pins.

## Parity surface covered

None. Appendix B has no metadata comparison or copy row. The one metadata
mention is cornerstone's source line count for its metadata package, which
this story does not claim to cover. The cornerstone floor is stated in the
transcription: 5.8.2 ships the metadata provider registry, the naturalized
field accessors and a numeric `isEqual` with `DEFAULT_EPSILON = 1e-5`, and
no comparison or copy workflow. This story adds a workflow the reference
does not have, which is the D1 new-API posture and not a parity claim.

## Deviations

None. No tolerance changes, no gate changes, no new `D-NN` row. The
clipboard is a browser API on a secure same-origin context and needs no
policy change.

## LLD impact

`/complete-feature` step 9 updates:

- `docs/lld/dicom-ingest.md`, the route paragraphs beside the
  `/conformance` description at its lines around 295 to `:299`, gaining
  `POST /metadata/compare`'s body, refusals and no-decode property.
- `docs/lld/feature-availability.md`, the tier-independent declaration for
  an attribute-only workflow, beside the existing mechanisms table.

## User-facing documentation impact

- `examples/folder-viewer/src/more.html`: the F-250 feature row at line
  179, from "Not yet. No compare or copy workflow" to the delivered
  statement with limits, and the metadata section at lines 484 to `:506`,
  whose status line and prose name compare and copy.
- `README.md`: item 8, the Headers paragraph at line 502 onward, gains the
  Compare section and the copy controls, with the limits.
- `examples/folder-viewer/src/use.html`: no change. The Use book documents
  the library chapters, and compare and copy are the folder viewer's own
  workflow, described in README and More. The `implement-feature.md`
  section 7 sweep over all three documents still runs, and any stale
  sentence the sweep finds is fixed there.

## Open questions

None. The recovered lead round-2 rulings settle the trimmed-text comparison,
full stored comparison for clipped/bulk rows, private keys, picker scope,
stale selection behavior and F-249 ownership. Coordinator choices: TSV uses
escaped displayed values, comparison does not promise numeric DS/IS equality,
and a VR mismatch including UN is changed. Independent design confirmation
is recorded in F-250-design-codex-pass-4.md. No future implementation may
reuse the earlier raw spelling OQ1 recommendation or invent a second text
projection.
