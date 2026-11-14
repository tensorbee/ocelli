# F-249, Searchable recursive metadata browser in the showcase

**Status**: approved
**Epic ref**: E38.44
**Sprint**: S48
**Estimate**: 4w

The story is the F-205 metadata browser remainder, named by
`docs/sprints/allocation.json`'s note for F-249 and by
`docs/lld/public-api.md:589` to `:590`. It extends the existing Headers
sheet rather than replacing it with a second viewer, per the allocation
note. Scheduling and one-viewer scope were authorized by the operator on
2026-11-08. The estimate is a provisional lead engineering estimate, not
measured capacity or a calendar promise.

The design is written against the tree at `0f6e4558` plus F-202's approved
plan (`.claude/plans/F-202-design.md`, status approved, not yet built) and
F-245 (integrated at `ac962c64`). F-225 is done and is the source of the
existing Checks half of the sheet. Every part of this plan that waits on
F-202 landing is listed under Dependencies. F-250 is designed on top of
this plan and binds to the contract in its own section below.

## Lead amendment after design round 1

The independent round 1 review found 10 defects, 8 smells and 4 nitpicks.
Each ruling, with where this revision applies it.

- **D1.** F-202's `MessageChannel` joins the decode worker to the render
  worker (F-202 plan 890, 1244 and AC12 at 1751). The page posts
  `{kind:"metadata", ...}` with `decodeWorker.postMessage` and the decode
  worker answers with `self.postMessage`. Applied in Scope, the consumer
  map and Dependencies.
- **D2.** `metadata(study, series, instance) -> Result<u32, String>`
  re-checks the kept UID triple and refuses `wrong-uid` before the walk,
  as `decode_staged` does (F-202 plan 1094, 1159 to 1161). Applied in
  Scope and in AC10, which gains a case naming a different instance.
- **D3, lead ruling.** F-202 does not keep the parsed object (F-202 plan
  1147 to 1157). F-249 keeps the parsed `DefaultDicomObject` at stage
  time with Pixel Data taken out after recording its byte length (F-202
  decodes from the body's part ranges anyway), so the walk runs on
  request without duplicating pixel bytes. Named as an F-249 edit to
  F-202's landed `stage_body` and its ownership row (F-202 plan 1722),
  with the retained bytes bound under Ownership and an AC16 that the
  kept object holds no Pixel Data value.
- **D4.** The per-VR VM table is written into Normative source, citing
  PS3.5 6.4 and 7.5. SQ is 1, the single-value VRs are 1, zero length is
  0, everything else is `multiplicity()`. The dash rendering is dropped.
  Fixture rows for OB 4 bytes, OW 4 bytes, OF 8 bytes, an LT containing
  a backslash and a two-item SQ are in AC2.
- **D5.** For an odd group the walker never consults the dictionary.
  `(gggg,0010-00FF)` is PrivateCreator, anything else gets an empty
  keyword plus a creator field resolved from its block. Fixture rows
  `(6001,0010)`, `(6001,1010)`, `(0011,0010)` "ACME" and `(0011,1001)`
  are in AC2.
- **D6.** dicom-rs is named the decode authority. The walker emits a
  named notice row whenever the declared character set was not applied.
  Fixtures with hand-computed text for ISO_IR 192 and ISO_IR 100
  non-ASCII PN values are in AC15, citing PS3.5 6.1.2.
- **D7.** `json_string` stays in `preview.rs`. `metadata_rows.rs` reuses
  the crate-private escaper pattern shared with `conformance.rs`, never
  a new pub escaper. Applied in Approach.
- **D8.** The write set gains `examples/folder-viewer/src/decode-worker.js`,
  `scripts/pin_and_size_check.py` `DECODE_EXPORTS` and its test, and
  `bin/ocelli.sh` line 70's suite description and the arm at 250 to 256.
  Shared writers are named per file. F-273-design.md is excluded from
  every search in this plan and was never opened.
- **D9.** The decode budget re-baseline is an operator approval item.
  The round 1 sentence claiming no recorded budget changes is corrected,
  the cause is named per the accept path, and the item sits under Open
  questions with measured or estimated bytes.
- **D10, lead ruling.** The presentation depth cap rises to
  `MAX_SEQUENCE_DEPTH` (64, `parse.rs:59`) with the visible marker kept,
  so SR content trees show in full. The 4096-row cap bounds the output.
  Round 1 open question 4 is closed.
- **S1.** Marker rows are rows. Fixtures at exactly 4096 total rows with
  no marker and at 4097 with the marker as row 4097. The `<=` mutation
  is named in AC5.
- **S2.** Every row carries a `kind` key. Markers are detected by kind,
  never by value equality, and the tests assert on kind.
- **S3.** Each text rule is stated and pinned in the fixture, citing
  PS3.5 6.2. Applied in Normative source and AC2.
- **S4.** Clipping happens while formatting, never by stringifying the
  whole value first. The computed worst-case JSON bound is stated in
  Scope.
- **S5.** The reply's `parseCount` source is named: the kept facts
  record. Applied in Scope and AC9.
- **S6.** `not-staged` is registered with its sentence and the place of
  registration is named. Applied in Scope.
- **S7 and round 1 open question 1, lead ruling.** The reply is a string
  parsed once by the page, inside an envelope. Open question 1 is closed.
- **OQ2, lead ruling.** The envelope echoes the generation, the UID
  triple and the page's request token, and the page checks all of them.
  Open question 2 is closed.
- **OQ3, lead ruling.** The badge hides and Checks names the refusal
  sentence without a story ID. Running `check_conformance` in the decode
  module is a proposed follow-up. Open question 3 is closed.
- **N1.** The phrase "AC7's fixture half" is deleted from the mutation
  sentence.
- **N2.** Open question 5's rationale is reworded: only
  `preview.rs:4286` compares the marker string, and nothing else in the
  tree does.
- **N3.** The registration is two edits, the arm at 250 to 256 and the
  description at line 70.
- **N4.** `metadata.rs:109` to `:118` is `from_data_set`, the
  encapsulated refusal is the `PixelSequence` arm at 281, and
  `from_object` is at 69. Citations corrected.

## Lead amendment after design round 2

The independent round 2 review found 9 defects, 9 smells and 4 nitpicks. It
confirmed against F-202's slot rules the round 1 rulings D1, D2 and D3, D4's
per-VR table, D5, D6 with the dcmjs range corrected to 12843 to 12862, D8,
D9, D10, S1, S2, S6, the open question rulings, the tiers, the prose and
every cited line it executed. Each round 2 ruling, with where this revision
applies it.

- **BOUND.** The creator cap drops from `VALUE_CAP` (1024) to 64
  characters: a Private Creator is LO, and PS3.5 6.2 gives LO 64 characters
  maximum. `metadata_rows_json` streams rows straight into one `String`
  with no intermediate `Vec` on the wasm path, and the buffer is freed
  after the copy-out through a new `release_metadata` export. The bound is
  restated as peak linear-memory growth per request, recomputed with
  `(GGGG,EEEE)` at 11 characters and a per-row structure of 128: 36,541,144
  bytes worst case. Every copy the worker and page make is named under the
  bound. Applied in Scope, the decode exports, the Ownership row, AC14 and
  Open question 1.
- **D1.** `parse_part10` runs `OddLengthStrategy::Fail` (`parse.rs:305`),
  so AC15's 15- and 13-byte PN fixtures would refuse to parse. Each gains a
  trailing 0x20 pad, 16 and 14 bytes, and the displayed text stays
  `Öhrström^Sven` because `to_str` trims the pad (dicom-core 0.10.0
  `value/primitive.rs:580`). Applied in AC15.
- **D2.** The private block rule is PS3.5 7.8.1: a creator (gggg,00xx) with
  xx in 10-FF reserves the block (gggg,xx00-xxFF), so an element's block is
  `eeee >> 8` and its creator is (gggg,00{block}). An element whose block
  byte is 0x00 to 0x0F has creator "". Groups 0001, 0003, 0005, 0007 and
  FFFF are not private groups. The round 1 rule block wrote `gggg>>8`,
  which is the group and not the block. Applied in Normative source and
  AC2.
- **D3.** The clip-while-formatting mechanism is stated: format per item
  from the `PrimitiveValue`'s items, `Str` and `Strs` trimmed with
  `trim_end_matches` (no allocation), numerics and tags by per-item
  `Display`, stop after `VALUE_CAP + 1` characters, trim before counting,
  and never call `to_str`, `to_string` or `{}` on a whole value, because
  dicom-core's `to_str` joins the whole value (`value/primitive.rs:577` to
  `:595`) and `Display` builds the whole `String` through `seq_to_str`
  (`value/primitive.rs:4161` to `:4199`). Tests: a source check that
  refuses those calls in metadata_rows.rs, an FD fixture whose full join
  exceeds the cap, and a fixture of 1024 characters plus one pad space
  that carries no suffix. Applied in Scope and AC3.
- **D4.** The kept remote object keeps the Pixel Data header with an empty
  value plus the recorded length. The walker takes it:
  `metadata_rows_with_pixel_lengths(object, &PixelValueLengths)`, added to the
  contract. The recorded figure is pixel_note's own: the fragment sum for
  encapsulated data, `checked_add`. New AC17: local and remote row JSON
  are byte-identical for the same native and encapsulated instance.
  Applied in Scope, the signatures, the contract, AC16 and AC17.
- **D5, lead ruling.** AC9 reads the live wasm record after the walk with
  `exportDecodedFrame(wasm, facts_ptr(), 76)` at offset 68, because F-202
  increments `parse_count` inside the single parse helper (F-202 plan 258
  to 260 and 1171 to 1177), so a walk-time re-parse would show in the live
  record but not in the worker's per-frame facts copy. The envelope's
  `parseCount` asserts 1. Round 1's S5 is restated. Applied in Scope and
  AC9.
- **D6.** On a decode trap or a remote release while the current
  headerToken request is pending, the sheet shows the registered sentence
  "the rows could not be read. Display again and reopen the sheet."
  instead of dropping the reply in silence. AC10 gains the case over
  F-202's decode-trap-probe. Applied in Scope, the state transitions and
  AC10.
- **D7.** AC5 is restated around the section marker: M meta rows plus 1
  section row plus (4095 - M) elements is 4096 rows with no marker, and
  one more element gives 4096 rows plus the row-cap marker at row 4097. M
  is stated from `FileMetaTable::to_element_iter` (dicom-object 0.10.0
  `src/meta.rs:860`) and computed by the fixture, not hard-coded.
  Applied in AC5.
- **D8, lead ruling.** `metadata_element_text` is dropped as redundant.
  For clipped and bulk values F-250 compares stored values through
  dicom-object equality on the element's value, which is declared not to
  be a second text projection, so an LT differing after character 1024 and
  an OB over 64 bytes compare correctly. Written into contract point 4,
  and the function leaves the signatures and the contract.
- **D9.** A private element keys on (group, creator, eeee & 0xFF), the
  same substitution at every private path segment including children of
  private sequences, and a missing creator keys as creator "" with the raw
  block byte, because two creator-less elements in different blocks would
  otherwise collide. Applied in contract point 2.
- **S2, lead ruling.** The per-VR VM rules are one crate-private function
  shared with conformance.rs's `value_count` (`conformance.rs:916` to
  `:927`). A zero-length value has VM 0 per PS3.5 6.4, binary included.
  The conformance outcome this changes is none today: a blank primitive is
  skipped before `value_count` is called (`conformance.rs:843` to `:846`)
  and `check_vm` refuses a measured 0 (`conformance.rs:961` to `:963`). A
  conformance test for the empty OB case is added. Applied in Normative
  source, AC2, Tests and Approach.
- **S3.** AC4 gains a parse_part10 fixture at exactly 64 open sequences
  with no marker (`parse.rs:527` admits 64) and asserts the marker path
  has exactly 64 `[0].` segments when an SQ at depth 64 carries an item.
  Applied in AC4.
- **S4.** A single "ISO 2022 IR 100" is applied by dicom-rs
  (dicom-encoding 0.10.0 `src/text.rs:246`), so the code-extension notice
  says "code extensions not applied" and fires on ISO 2022 multi-term
  cases only. An empty first term is the default repertoire, not unknown,
  and gets no notice. A (0008,0005) nested in an item is applied by the
  same stateful decoder wherever it appears (dicom-parser 0.10.0
  `src/stateful/decode.rs:872`, the shared reader at
  `src/dataset/read.rs:528`), so the notice rules run per declaration and
  contract point 8 covers nested sets. Applied in Normative source, AC15
  and the contract.
- **S5.** AC16 gains a second half: F-202's native and encapsulated decode
  fixtures are re-run after the Pixel Data removal, because `open_frame`
  takes `&ParsedDicom` (`frame_open.rs:365`). Applied in AC16.
- **S6, lead ruling.** The envelope's `generation` is the page's remote
  generation token, F-202 plan 1727's "One remote generation token" owned
  by the page's remote setter. The other three generations at F-202 plan
  1721 to 1728 are named and rejected under Scope. Applied in Scope and
  the consumer map.
- **S7.** The shared escaper is preview.rs `json_string`'s rules
  (`preview.rs:4182` to `:4198`, the arms at `:4186` to `:4194`) ported
  byte for byte, with U+0085 and U+0008 fixtures, so the local route's
  bytes do not change under AC8. conformance.rs's `json_string` is
  serde_json-backed (`conformance.rs:2077`) and is not the source.
  Applied in Approach and the Tests table.
- **S8.** The doc contract "must not be logged" joins metadata_rows_json
  and the worker envelope, the sentence headers_json already carries
  (`preview.rs:4099`). New AC18 plants sentinel patient values and checks
  the console output and page errors on the remote path. Applied in
  Scope, AC18 and the Tests table.
- **S9.** Open question 1 now states both branches: if the decode build
  already links the dictionary alias table (likely through F-202's
  `by_tag`), the cost is the walker only, and otherwise the alias strings
  are added, measured this session at 125,838 bytes over 5,344 entries in
  dicom-dictionary-std 0.10.0. Measured at implementation. Applied in
  Open question 1.
- **N1.** `(GGGG,EEEE)` is 11 characters, not 12, and the per-row
  structure is 128 as itemised, against the review's about 127, which
  counted a bulk row that is never clipped. The bound recomputes to
  36,541,144 bytes.
- **N2.** The remote reply's triple is checked against the expected triple
  held beside `vp.remoteDisplayed`. The consumer map says so.
- **N3.** Contract point 6 gains that the Name cell shows the creator when
  the keyword is empty, that `colSpan` is 5, and that `td` collapses
  leading spaces.
- **N4.** The browser tests row includes AC15's browser rows and AC4's
  browser case.

## Lead amendment after design round 3

The coordinator applies the recovered round-4 findings: legal even-length
fixtures, a full Pixel Data row contract, page-owned trap refusal, exact
JSON allocation, explicit whole-value conversion bans and VM helper tests.
F-250's frozen comparison contract is updated below before its design.

## Operator decision, 2026-11-14

The operator answered Apply recommendations in S48's consolidated round.
The measured decode-module re-baseline is authorized only through the
explicit decode accept path on the F-202 landing base. No guessed size or
main-module accept path is authorized by this answer. Material behavior
choices above remain the contract, independent review remains required.

## Normative source, transcribed

### What the tree does today, transcribed exactly

The local transport is `headers_json` at
`examples/folder-viewer/src/preview.rs:4104` to `:4126`. It parses the Part
10 bytes once with `parse_part10`, pushes the file meta elements first
(`preview.rs:4109` to `:4121`, through `meta_text`), then walks the data set
with `push_dataset` (`preview.rs:4220` to `:4251`). Each row is
`HeaderRow { tag, vr, name, value }` (`preview.rs:4144` to `:4149`) and the
JSON carries exactly those four keys in that order (`preview.rs:4200` to
`:4218`).

```text
row keys: "tag", "vr", "name", "value"
tag    = the path for nested rows, the bare tag otherwise
         path shape  "(gggg,eeee)[i].(gggg,eeee)[j]. ..."  0-based item
         ordinals, built at preview.rs:4246 as format!("{shown}[{index}].")
vr     = VR::to_string(vr)
name   = dict.by_tag(tag).alias(), or "" when the dictionary has no entry
         (preview.rs:4272 to :4275, unwrap_or_default)
value  = clip_text(text), at most VALUE_CAP characters
```

The three caps, with their exact constants and texts:

```text
preview.rs:139  const MAX_HEADER_ROWS: usize = 4096;
preview.rs:140  const VALUE_CAP: usize = 1024;
preview.rs:141  const BULK_TEXT_CAP: usize = 64;
```

- The row cap emits one marker row with all fields empty and
  `value == "further elements omitted"`, suppressed when it would repeat
  (`preview.rs:4280` to `:4296`). At the cap the data rows fill
  `MAX_HEADER_ROWS` slots and the marker is the final row, row 4097 in
  the 1-based reading, which is today's observable shape. The only
  comparison against the marker string in the whole tree is the dedup
  check at `preview.rs:4286`. A search for `further elements omitted`
  over `*.rs`, `*.mjs`, `*.html` and `*.js` this session returns only
  `preview.rs:4286` and `:4292`.
- The value cap appends `" [truncated]"` after the kept characters
  (`preview.rs:4306` to `:4313`). The count is characters, measured with
  `chars().count()`.
- Binary VRs (OB, OW, OF, OD, OL, OV, UN) whose value exceeds 64 bytes
  render as `"{bytes} bytes"` (`preview.rs:4358` to `:4370`), and Pixel Data
  renders as a byte count through `pixel_note` (`preview.rs:4383` to
  `:4402`), never as bytes. `pixel_note` sums fragment lengths with
  `checked_add` and answers `"byte length overflowed"` on overflow.
- The depth cap is silent. `push_dataset` returns after pushing an element
  at depth 6 and never emits a marker for its dropped children
  (`preview.rs:4239` to `:4241`). This is the defect this story repairs.
- The SQ value text is `"{count} items"` (`preview.rs:4332` to `:4339`),
  with the count from `items().len()`.

The page side is the Headers sheet. `openHeaders` at
`examples/folder-viewer/src/page.html:7051` reads
`currentImage(activeViewport())` and returns when there is no image, bumps
`headerToken` (`:7054`), clears the rows, fetches, and drops every late
reply by token comparison (`:7070`, `:7074`, `:7077`, `:7085`, `:7089`).
`paintHeaderRows` at `:7108` filters with one substring test over
`tag + " " + vr + " " + name + " " + value` lowercased (`:7116`) and
appends four `td` cells per row through `textContent` (`:7118` to
`:7122`), so DOM metacharacters in values cannot become markup. The modal
is a full-screen fixed overlay (`#modal`, `page.html:558` to `:566`), so
viewer interaction is blocked while it is open. Esc closes it
(`page.html:6841`) and `closeModal` bumps the token (`:7127` to `:7131`).
`postHeaders` at `:2148` to `:2157` retries once on 410 by re-ensuring the
held file id. The route is `POST /headers`
(`examples/folder-viewer/src/serve.rs:2267` to `:2268`) over
`held_or_body_json` (`serve.rs:2275` to `:2294`): an id with a body is 400,
an unknown or retired id is 410, and the refusal forms are shared with
`/conformance` (`serve.rs:2296` to `:2299`). The sheet's markup holds
`#filter` (`page.html:978`), the four-column thead (`:981`), `#header-rows`
(`:982`) and the `headerRows` array (`:1331`). `showHeaderMessage` writes
`colSpan = 4` (`:7102`). The badge and Checks are driven by the shown
local file (`:7136` to `:7146` and `:7267` to `:7273`).

The typed model the story builds beside is `crates/ocelli-dicom/src/metadata.rs`.
Its module doc cites PS3.5 sections 6.2 and 7.1 (`metadata.rs:1` to `:5`),
and its BulkDataURI and InlineBinary constructors cite PS3.18 F.2.2
(`metadata.rs:196` and `:212`). `from_object` is the public entry at
`metadata.rs:69` and delegates to the private `from_data_set` at
`metadata.rs:109` to `:118`. The encapsulated refusal is the
`DicomValue::PixelSequence` arm at `metadata.rs:281` to `:283`. Its
carriers are exactly:

```text
MetadataValue: Empty, Text, Tags, Bytes, Signed16, Unsigned16, Signed32,
Unsigned32, Signed64, Unsigned64, Float32, Float64, Dates, DateTimes,
Times, Sequence(Vec<MetadataSet>), PersonNames, BulkDataUri, InlineBinary,
WithNullSlots                       (metadata.rs:292 to :333)
```

`PersonNames`, `BulkDataUri`, `InlineBinary` and `WithNullSlots` are
constructed only from DICOM JSON ingest (PS3.18 F.2 carriers). A Part 10
parse produces only `PrimitiveValue` shapes through `from_primitive`
(`metadata.rs:338` to `:357`), so those four carriers cannot arise on
either source this story browses. The tree's own VM authority is
`crates/ocelli-dicom/src/conformance/vm.rs:1` to `:6`: PS3.6 2026d Table
6-1, transcribed as minimum and maximum value counts, because VM is not in
`dicom-dictionary-std`.

`crates/ocelli-dicom/src/parse.rs:59` sets `MAX_SEQUENCE_DEPTH: usize = 64`,
the parse refusal for pathological nesting. Its doc at `parse.rs:41` to
`:59` derives it from the deepest known shape, the PS3.16 2026d
measurement chain of eight open Sequences, ten wrapped, times four, to the
next power of two. `ParseLimits::decoded_dataset_max`
(`parse.rs:219` to `:230`) caps the raw decoded data-set bytes the crate
materialises, and its own doc warns that this is not a guarantee about
object heap size. The presentation depth cap of 6 in `preview.rs:4239` is
a separate, smaller, silent bound. The parse also refuses odd-length
values: the collector options set `OddLengthStrategy::Fail`
(`parse.rs:303` to `:307`, the strategy at `:305`), which is why AC15's
character-set fixtures carry a trailing 0x20 pad.

Two serialisation precedents sit in the tree. The crate already
serialises its own report: `conformance_json` at
`examples/folder-viewer/src/preview.rs:4139` to `:4142` calls
`check_conformance(&parsed).to_json()` and its doc says the report is
`ocelli-dicom`'s own serialisation. And `headers_json`'s doc
carries the log contract: "The caller must not write the JSON to a log."
(`preview.rs:4096` to `:4099`, the sentence at `:4099`). The local
route's escaper is the hand-rolled `json_string` at `preview.rs:4182` to
`:4198`, whose arms at `:4186` to `:4194` escape `"`, `\`, `\n`, `\r`,
`\t`, write every other control character as lowercase four-digit
`\u00xx`, and push everything else through unchanged. conformance.rs's
own `json_string` at `conformance.rs:2077` to `:2080` is
serde_json-backed and does not share those arms, so the crate's escaper
is ported from preview.rs, byte for byte, per round 2's S7. The tag
speller there is `tag_text` at `conformance.rs:2119`. The file meta rows
the walk emits first come from `FileMetaTable::to_element_iter`
(dicom-object 0.10.0 `src/meta.rs:860`), which is also how AC5 states M.

The tree's own character-set facts sit in `conformance.rs`:
`CharsetUndeclared` cites PS3.5 6.1.2.2 (`conformance.rs:302`), and the
state records `utf8 = code == "ISO_IR 192"` and an ISO 2022 extension
detection (`conformance.rs:870` to `:881`). The multiplicity rule cites
PS3.5 6.4 (`conformance.rs:305`).

### The per-VR VM table (PS3.5 6.4 and PS3.5 7.5)

The walker computes one VM per element row. The rules, in the order they
apply:

```text
zero length            0   an empty element, an empty primitive, an SQ
                           with no items
SQ                     1   the value is one sequence, PS3.5 7.5, and the
                           row's value text is "n items"
OB OD OF OL OV OW UN   1   one long or undefined-length value, the byte
UT UR LT ST                count is not a count of values, PS3.5 6.4
everything else            multiplicity() of the primitive,
                           dicom-core 0.10.0 value/primitive.rs:415 to
                           :435, reached through the tree's lock
```

`multiplicity()` returns 0 for `Empty`, 1 for `Str`, the component count
for `Strs` and `Tags`, the byte count for `U8`, and the element count for
the numeric and temporal variants (`value/primitive.rs:415` to `:435`).
Applying `multiplicity()` to an OB element would answer the byte count,
which is exactly the wrong reading of PS3.5 6.4 for the single-value
binary VRs, so the table above precedes it. A backslash inside an LT,
ST, UT or UR value is a character of the one value and not a separator,
which is why those VRs are 1. The zero-length row precedes the binary
row, so a zero-length value is VM 0, binary included, per PS3.5 6.4.

The rules are written once, as one crate-private function in
`metadata_rows.rs`, shared with conformance.rs's `value_count`
(`conformance.rs:916` to `:927`), which delegates to it. Round 2's S2
rules that a zero-length value has VM 0, binary included. The conformance
outcome this changes is none today, stated plainly: the walk skips a
blank primitive before `value_count` is called (`conformance.rs:843` to
`:846`) and a zero-length binary is blank because
`primitive.multiplicity() == 0` is its blank test
(`conformance.rs:909` to `:913`), and `check_vm` refuses a measured 0
anyway (`conformance.rs:961` to `:963`). The shared function is still
written with the zero-length row first, because the metadata walker does
reach it with a zero-length binary, and a conformance test for the empty
OB case pins the no-finding outcome.

### The text rules (PS3.5 6.2)

The stored spelling rules the fixture pins, each verified against the
locked dicom-core 0.10.0 source this session:

- `to_str` trims trailing spaces and NULs from string values and joins
  multiple values with a backslash (`value/primitive.rs:577` to `:595`,
  the `trim_end_matches([' ', '\u{0}'])` calls at `:580`, `:583` and
  `:588`).
- Binary numerics are Rust `Display`: `to_str` falls through to
  `prim.to_string()` and `Display` joins items with a backslash
  (`value/primitive.rs:4161` to `:4194`). An OB or OW value at or under
  64 bytes is therefore a decimal backslash list such as `1\2\3\4`.
- An AT value renders through `Tag`'s `Display` as `(GGGG,EEEE)`
  (`dicom-core 0.10.0 src/header.rs:1028` to `:1031`), and several tags
  join with a backslash.

### Odd groups and private creators (PS3.5 7.8.1)

For an odd group the walker never consults the dictionary.
`StandardDataDictionary::indexed_tag` tries the exact tag, then the
repeating-group lookup, so `(6001,0010)` resolves to the `(6000,0010)`
entry and would be named OverlayRows
(`dicom-dictionary-std 0.10.0 src/data_element.rs:94` to `:124`, the
`by_tag` delegate at `:136` to `:138`). The walker's own rules are,
restated per round 2's D2 from PS3.5 7.8.1: a creator (gggg,00xx) with xx
in 10-FF reserves the block (gggg,xx00-xxFF), so an element's block is
`eeee >> 8` and its creator is read from (gggg,00{block}) in the same
container.

```text
odd groups 0001, 0003, 0005, 0007 and FFFF
                                   not private groups. The dictionary is
                                   consulted as for an even group and no
                                   creator machinery applies.
(gggg,00xx), xx in 0x10..=0xFF     the PrivateCreator of block xx, named
                                   "PrivateCreator", its own value is the
                                   creator string
(gggg,eeee), eeee >> 8 = xx with   keyword "" and the creator field is
xx in 0x10..=0xFF                  the value of (gggg,00xx) in the same
                                   container, "" when that element is
                                   absent
(gggg,eeee), eeee >> 8 in          keyword "" and creator "", because no
0x00..=0x0F                        creator element exists for that block
```

The block-byte 0x00 to 0x0F row is the round 2 D2 correction: PS3.5 7.8.1
gives no creator element for those blocks, so the creator is "". The five
groups named in the first row are the ones PS3.5 7.8.1 excludes from
private use. The standard is not in the tree, so both rows cite the round
2 ruling and the tree's own transcription: the tree's `PrivateCreator`
record, group, slot and creator string, with its 0x10 to 0xFF doc, is the
precedent (`crates/ocelli-dicom/src/frame_open.rs:200` to `:209` and
`:218`, citing PS3.5 7.8.1).

### The Specific Character Set (PS3.5 6.1)

The decode authority is dicom-rs. `read_value_cs` applies only the first
term of a multi-valued Specific Character Set and falls back to its
current codec silently for an unknown code
(`dicom-parser 0.10.0 src/stateful/decode.rs:863` to `:890`, the
`parts.first()` at `:876` and the warn-and-ignore at `:878`). A single
"ISO 2022 IR 100" is applied: `from_code` resolves it
(`dicom-encoding 0.10.0 src/text.rs:246`), so a one-term ISO 2022 code is
not a notice case. The tree's conformance module already tracks the same
facts (`conformance.rs:870` to `:881`). dcmjs warns or throws where
dicom-rs is silent, at `build/dcmjs.es.js:12843` to `:12862` in the
installed dcmjs 0.52.0, so silence is below the floor the reference sets.

The walker therefore emits a named notice row, kind `notice`, whenever a
declared character set was not applied. The triggers, per round 2's S4:

```text
multi-term, no ISO 2022 term
                    the value holds more than one term: only the first
                    is applied, and the fixed sentence names that
code extension      the value holds more than one term and a term other
                    than the first begins with "ISO 2022": the fixed
                    sentence is "code extensions not applied"
unknown code        the first term is non-empty and resolves to no known
                    character set
```

An empty first term is the default repertoire, not unknown, and gets no
notice: `from_code("")` resolves to nothing and the decoder keeps the
repertoire in force. A nested `(0008,0005)`, inside an item, is applied
by the same stateful decoder wherever it appears, because the reader
calls `read_value` for every element header it reads, item elements
included (`dicom-parser 0.10.0 src/stateful/decode.rs:872` and
`src/dataset/read.rs:528`), so the same three triggers are evaluated at
the nested declaration's own row. One notice row follows each
`(0008,0005)` element row whose declared set was not applied,
immediately after it, at that element's path, the bare tag at top level.
The common file declares once, so one notice row appears in practice. Its
`vm` is null and its value text is a fixed sentence naming the class,
with no data value echoed. When every declared set was applied, no
notice row appears. The known-code test is
`SpecificCharacterSet::from_code` (`dicom-encoding 0.10.0
`src/text.rs:172`), which `ocelli-dicom` already depends on.

### The F-202 contract this story joins

F-202's approved plan is the normative source for the remote half. The
sentences this story builds on, each read this session:

- The two workers are wired by a `MessageChannel` created on the page,
  because workers cannot address each other without one and the page must
  not relay pixel buffers (F-202 plan 890). The channel joins the decode
  worker to the render worker. The page talks to the decode worker over
  the worker object's own port, and the decode worker answers the page
  with `self.postMessage`.
- The decode build's export surface is F-202 Scope item 1's list, with
  `stage_body(ticket, len, boundary, study, series, instance) ->
  Result<u32, String>` at plan 1094 and `decode_staged(frame, study,
  series, instance)` in the same list. Refusal strings are the viewer's
  stable code vocabulary: `wrong-uid`, `not-part10`,
  `unsupported-syntax`, `too-large`, `decode`, `frame`, `voi-lut`,
  `modality-lut`, `attribute` (plan 1107 to 1109).
- `stage_body` runs the F-245 bounded parse exactly once
  (`DicomwebSource::consume_borrowed` with
  `SourceResponseKind::WadoRsInstances { boundary }`,
  `crates/ocelli-dicom/src/dicomweb.rs:204` to `:243`), refuses a
  contradicting UID triple (`wrong-uid`), and keeps the frame count, the
  per-frame attribute table, the part ranges and the transfer syntax. It
  does not keep the parsed object (F-202 plan 1147 to 1157).
- `decode_staged` re-checks the kept UID triple against its three
  expected arguments before the codec runs, and a request for another
  instance is `wrong-uid` (F-202 plan 1159 to 1161).
- The 76-byte facts record carries `parse_count` at offset 68, the
  bounded parses run for the staged instance, 1 from the stage-time
  parse, and a higher number after a frame step is a re-parse (F-202 plan
  1208 to 1210). The decode worker keeps the facts object of every
  decoded frame, keyed by frame index, for the life of the staged
  instance (plan 1244 to 1247).
- The decode worker's message set is `stage`, `decode`, `facts`, `frame`,
  `show`, `settle`, `status` and `trap` (plan 1248 to 1253). Both scripts
  wrap every export call so a wasm trap is caught and refuse unknown
  message fields.
- F-202 AC12 (plan 1751): no `ArrayBuffer` travels from either worker to
  the page, ever. The facts record travels as a plain object.
- The ownership row for the parsed instance and attribute table is
  F-202 plan 1722: acquired by the decode route at stage time, lifetime
  the decode slot's generation, commit point the first `decode_staged`
  after `stage_body`.
- The remote-state field is `vp.remoteDisplayed`, set true at the
  activation function `showRemoteFrame(vp)` and cleared only by
  `remoteRelease` (plan 2569 to 2571).
- The decode module's graph is held to a recorded allowlist by D-35 and
  its size to `ci/wasm-decode-size.json` re-baselined only through an
  explicit accept path (`scripts/pin_and_size_check.py`), per F-202 AC11
  and R3. `DECODE_EXPORTS` at `scripts/pin_and_size_check.py:93` to
  `:98` is checked against the generated bindings at `:565`, and its
  test runs inside the `wasm` gate (`bin/ocelli.sh:315` to `:320`).
- `parse_count` is incremented inside the single parse helper on every
  bounded parse and is never assigned (F-202 plan 258 to 260 and 1171 to
  1177), so the live record's field at offset 68 reads 1 after staging
  and would read higher after any walk-time re-parse. The worker-held
  facts object of each decoded frame (plan 1244 to 1247) is materialised
  at decode time and is not refreshed, which is why AC9 reads the live
  record instead of the copy.
- The copy-out is the landed `exportDecodedFrame(wasm, ptr, len)`
  (`packages/core/src/bulk.ts:401` to `:412`), which copies
  `[ptr, ptr + len)` into a fresh `ArrayBuffer`. The metadata route
  reuses it for the row JSON.
- F-202's ownership table names four generations (plan 1721 to 1728): the
  provider's generation at 1721, the decode slot's generation at 1722,
  the remote view state's "One remote generation token" at 1727, and the
  worker instances' page-owned generation counter at 1728. The page sends
  and compares the third, per round 2's S6, under Scope.
- The decode-trap-probe is F-202's AC25 (plan 1764): with
  `OCELLI_TEST_ARMING` set, `serve.rs` serves the decode route from
  `crates/ocelli-wasm/target/decode-trap-probe` and the armed worker
  calls `panic_probe_trigger()` after `stage_body` succeeds. The
  registered trap sentence is "The viewer worker stopped. Display again
  to refetch the instance and restart." (plan 1409). AC10's trap case
  rides that probe.

### HLD sections

`docs/hld/07-concurrency-and-typescript.md`, section 10:

```text
- DOM, pointer, touch and wheel events; canvas lifecycle; ResizeObserver

- The SVG annotation drawing layer — DOM-native, and faster left there

- Tool interaction state machines; the geometry and hit-testing behind them
  is Rust, in ocelli-geom
```

The browser sheet, its search state and its table are DOM and stay
TypeScript in the page. The row projection is Rust.

`docs/hld/23-performance-rules.md`, section 26:

```text
No allocation in the render loop.

One queue.submit() per frame.

Prefer a uniform update to a texture update. Window/level is thirty-two bytes, not a re-upload.

Batch pointer events into one command buffer per animation frame. Never cross the boundary per event.

Measure with the benchmark harness before optimising anything. The intuitions that work in JavaScript do not transfer.
```

The metadata walk runs on sheet open or on one worker message. It is never
in the render loop.

`docs/hld/21-worker-protocol.md`, section 24:

```text
main -> decode : { kind:'decode', seriesId, frameIndex, buffer } [transfer]
decode -> render : { kind:'frame', frameId, buffer, meta } [transfer]
main -> render : { kind:'commands', buffer } [transfer]
render -> main : drained event ring [copy]
// Always transfer, never copy:
// worker.postMessage(msg, [msg.buffer]);
```

The metadata reply is attribute rows only. It carries no buffer and no
transfer, so it does not depart from these lines. No new deviation is
needed for it.

`docs/hld/05-rendering.md`, section 7, for the tier question:

```text
**Two capability tiers, one codebase.** Tier A is WebGPU: compute shaders, storage buffers, 3D textures to 2048. Tier B is WebGL2 through wgpu's downlevel profile: fragment shaders only, no compute, no storage buffers, a conservative 3D-texture floor of 256. Every feature declares the tier it needs; the tier resolves once at startup.
```

Deviation D-07 adds tier C. The tier answer for this story is not
applicable on all three, with the reasoning under Boundary and tier.

### The cornerstone3D 5.8.2 floor

The reference's metadata half is the priority-ordered provider registry,
the Part 10 buffer per image id, the lazy dcmjs naturalisation and the
order-preserving sequence mapping. Accessors are `getNaturalizedField`,
`getNaturalizedString` and `getNaturalizedNumber`. Provenance, stated
plainly: this session opened the installed sources at
`/Users/atulsharma/Documents/projects/tensorbee/ocelli/tools/oracle/node_modules`,
where `@cornerstonejs/metadata 5.8.2` holds the priority-sorted
`addProvider` (`dist/esm/metaData.js:5` to `:16`), the
`getNaturalizedField.js` accessors with `getNaturalizedString` and
`getNaturalizedNumber` beside it, and the dcmjs-backed naturalisation
handlers under `dist/esm/utilities/metadataProvider/`, and where
`@cornerstonejs/core 5.8.2` and `dcmjs 0.52.0` sit in the same tree. The
dcmjs character-set sentences are read directly at
`build/dcmjs.es.js:12843` to `:12862`. The appendix's metadata line is a
line count only (`docs/hld/B-parity-surface.md:33`, "metadata 6,395").
The reference ships no browser UI of its own, so the sheet's presentation
is not a parity claim and the More row says so.

## What the specification does not cover

The HLD specifies no metadata browser. Nothing in `docs/hld/` names the
sheet, its columns, its search behaviour, its caps or a remote-metadata
route. The decisions this plan makes that no specification makes for it:

1. The row JSON gains `vm`, `depth`, `creator`, `clipped`, `bulk` and
   `kind` additively, after the four existing keys, which keep their
   names, meanings and order.
2. VM follows the per-VR table above, written once as one crate-private
   function shared with conformance.rs's `value_count` (round 2's S2).
   Marker and notice rows carry `vm: null`, and the page renders that as
   an empty cell. The round 1 dash rendering is dropped.
3. The presentation depth cap rises from 6 to `MAX_SEQUENCE_DEPTH` (64)
   with a visible marker row naming the truncated element's path, per
   the lead ruling D10. From a `parse_part10` object the marker is
   unreachable today, because the parse refuses deeper nesting first,
   and the fixture reaches it by building a deeper object directly.
4. Every row carries a `kind` discriminator, and markers are detected by
   kind and never by value equality.
5. The sheet emits one `File Meta Information` section marker row before
   the file meta rows, and a named notice row after each `(0008,0005)`
   element row whose declared character set was not applied, at that
   element's path, with the round 2 S4 trigger classes.
6. Search keeps the substring filter and adds navigation: a match counter,
   next and previous controls, Enter and Shift+Enter, and a highlighted
   row scrolled into view.
7. On a remote frame the sheet asks the decode worker for the staged
   instance's rows through the page's worker port and the worker's own
   reply, never touches local file ids, and the Checks section and badge
   are refused by name there.
8. The row projection moves to `ocelli-dicom` so the local and decode
   routes share one walker, and F-250 binds to the contract below.
9. The decode route keeps the parsed object at stage time with the Pixel
   Data header retained, its value emptied and the recorded byte length
   held beside it. This is an F-249 edit to F-202's landed `stage_body`
   and its ownership row, and the walker takes the recorded length
   through `metadata_rows_with_pixel_lengths`.
10. The React boundary demo panel keeps its unavailable sentence. The
    delivery is recorded in the LLD, following F-205's preferences
    precedent.
11. `metadata_rows_json` streams rows straight into one `String` with no
    intermediate `Vec`, on the wasm path per round 2's BOUND and on the
    local JSON path with it, one walk over a sink shared with the
    `Vec`-returning functions, and the export buffer is freed after the
    copy-out through `release_metadata`.
12. `metadata_element_text` is dropped as redundant (round 2's D8). F-250
    compares clipped and bulk values through dicom-object equality on
    the element's value, declared not to be a second text projection,
    and reads ordinary row text from the rows themselves.

Each is stated here so the review can challenge it. One of them changes a
recorded budget and is an operator approval item: the decode module's
size record is re-baselined through the explicit accept path, under Open
questions. No tolerance, gate or other recorded budget changes.

## Problem and reproducer

Source identity `0f6e4558`, sprint worktree. Open the folder viewer on a
local folder, press D.

Current behavior: the sheet lists the data set as stored in a flat table
and filters it by substring. Five observations make the story.

1. A sequence nested more than six levels is truncated with no marker
   (`preview.rs:4239`), so deep content is silently absent. SR content
   trees are 8 to 10 deep by the derivation at `parse.rs:41` to `:59`,
   so a real SR is already cut.
2. There is no value multiplicity column, so a reader cannot see that a
   `DS` element carries two values without counting backslashes, and no
   way to tell a byte count from a value count.
3. Search hides non-matching rows and has no navigation, so two elements
   with the same tag in different sequence items cannot be walked to.
4. After F-202 lands, a remote frame drawn in a cell that holds a local
   image leaves `openHeaders` reading `currentImage(activeViewport())`
   (`page.html:7052`) and posting the local file's metadata over the
   remote frame. That is the sprint's stated defect class, a local label
   left over a remote frame (`docs/sprints/CURRENT_SPRINT.md:51`).
5. The badge and the Checks section are driven by the shown local file
   (`page.html:7136` to `:7146`, `:7267` to `:7273`) and would report a
   local file's findings over a remote frame.

Why this is a story: the reference reads the displayed instance's
metadata in full from its provider, and the More page already records the
gap as "Recursive browsing, comparison and copy workflows remain"
(`examples/folder-viewer/src/more.html:486`), with the comparison row at
`:178` and the index entry at `:234` marked partial.

## Scope, API and compatibility

All three special Pixel Data tags (7FE0,0010),(7FE0,0008),(7FE0,0009)
are always bulk byte-count notes on both local and kept/remote row paths,
even when their value is <=64 bytes. This is a deliberate compatibility
change for small Float/Double Float Pixel Data, which previously showed
numeric text. Other OF/OD elements keep their ordinary VR text/bulk rule.
Add OF8/OF68 and OD8/OD72 special-tag fixtures, each with local versus
emptied-kept row equality, retained VR, proper VM and original-length note.
An originally empty value has VM0, a nonempty binary value VM1. Preserve
that distinction when a recorded length is zero, rather than pretending
removed nonempty data was originally empty. The old local keys remain,
but AC8 must not claim small floating Pixel Data text is unchanged.


When pixel_len is Some, the (7FE0,0010) row retains its VR, VM1 for its
binary VR (including encapsulated OB), bulk=true and the recorded-length
note. Float Pixel Data (7FE0,0008) and Double Float Pixel Data (7FE0,0009)
are likewise emptied with their original lengths recorded before removal.
Date, DateTime and Time use per-item Display, and cannot arise under the
Preserved parse mode. No whole-value conversion is permitted.


### In scope

- A shared row projection in `ocelli-dicom`, used by the local route and,
  after F-202 lands, by the decode route, and bound as F-250's walker.
- The additive row fields, the `kind` discriminator, the depth marker,
  the file meta section marker, the character-set notice row and the
  raised depth cap.
- The page's VM column, depth indentation, search navigation, remote
  branch, Checks refusal and badge suppression on the remote path.
- A `metadata` message to the decode worker and its three wasm exports:
  `metadata`, `metadata_ptr` and `release_metadata`.
- The stage-time kept object in the decode module: the Pixel Data header
  retained, its value emptied, and the recorded byte length held beside
  it.
- The decode module's export list, size record and graph test updates.

### Explicit non-goals

- No compare or copy workflow. That is F-250, which binds to the
  contract below.
- No `@ocelli/core` export. The page and the worker scripts are the only
  callers, and F-202's non-goal sentence stands: a wrapper waits for a
  second caller.
- No editing, no writing back, no export of the table.
- No automatic fetch of a BulkDataURI. The carrier cannot arise on a
  Part 10 parse, and the browser never fetches metadata it did not parse.
- No browsing of QIDO result rows. The browser shows the displayed
  instance.
- No display of resolved values. The sheet shows stored spellings only.
  It never resolves windows, rescale or geometry, so it cannot drift from
  F-202's shared resolvers. The facts record's applied window is not
  shown in place of the stored `(0028,1050)` row.
- No rewrite of the sheet into a DOM tree. The flat table with paths and
  indentation stays. A nested tree with lazy expansion is a rejected
  alternative under Approach.
- No rename of the sheet. The visible name stays Headers, because the
  conformance badge and Checks live on it and README step 8 and the D key
  tooltip name it that way.
- No conformance checking of the staged instance. Running
  `check_conformance` in the decode module is a proposed follow-up under
  Open questions, not this story.

### Concrete signatures

The shared projection, new module `crates/ocelli-dicom/src/metadata_rows.rs`:

```rust
pub struct MetadataRow {
    pub tag: String,     // the path for nested rows, the bare tag otherwise
    pub vr: String,
    pub keyword: String, // the dictionary alias, "" when unknown or private
    pub value: String,   // the stored spelling, clipped, or a byte note
    pub vm: Option<u32>, // the per-VR table's count, None for marker rows
    pub depth: u32,      // 0 top level
    pub creator: String, // the private creator of an odd-group element, ""
    pub clipped: bool,   // the value was clipped at VALUE_CAP
    pub bulk: bool,      // the value is a byte-count note, not stored text
    pub kind: RowKind,   // Element, Section, DepthCap, RowCap, Notice
}

pub struct PixelValueLengths {
    pub pixel: Option<usize>,  // (7FE0,0010)
    pub float: Option<usize>,  // (7FE0,0008)
    pub double: Option<usize>, // (7FE0,0009)
}

pub fn metadata_rows(object: &DefaultDicomObject) -> Vec<MetadataRow>
pub fn metadata_rows_with_pixel_lengths(
    object: &DefaultDicomObject,
    lengths: &PixelValueLengths,
) -> Vec<MetadataRow>
pub fn metadata_rows_json(object: &DefaultDicomObject) -> String
pub fn metadata_rows_json_with_pixel_lengths(
    object: &DefaultDicomObject,
    lengths: &PixelValueLengths,
) -> String
```

One internal walk feeds all four. It takes a sink and is instantiated
exactly two ways today: the `Vec` collector behind `metadata_rows` and
`metadata_rows_with_pixel_lengths`, and the JSON writer behind
`metadata_rows_json` and `metadata_rows_json_with_pixel_lengths`, which
formats each row into one `String` as the walk yields it, so no
`Vec<MetadataRow>` is built on a JSON path (round 2's BOUND). The
lengths argument supplies a tag-keyed override for each of Pixel Data,
Float Pixel Data and Double Float Pixel Data emptied at stage time. Record
the original byte length before removing each value, with checked fragment
sums for encapsulated Pixel Data. The override is used only at that tag,
retaining its VR, binary VM1, bulk flag and original-length note. Default
all-None computes each note from the object as on the local route. The
three lengths are independent, never one scalar applied to whichever tag
happens to be walked. A unit fixture contains different OF/OD lengths and
asserts local/emptied-kept JSON equality for both, plus the native and
encapsulated Pixel Data cases. This is metadata equivalence, not a claim
that F-202 displays an unsupported float syntax. `metadata_element_text` is dropped from this plan, redundant under
round 2's D8: F-250 compares clipped and bulk values through dicom-object
equality on the element's value and reads ordinary row text from the rows
themselves.

The three cap constants move into the crate as `pub`:
`MAX_HEADER_ROWS = 4096`, `VALUE_CAP = 1024`, `BULK_TEXT_CAP = 64`. The
walk is infallible over an already parsed object: every element yields a
row, caps become marker rows, and pixel data and encapsulated fragments
become byte-count notes. Refusals stay where they are today:
`headers_json` keeps `parse_part10` and answers `NotPart10` before any
walk.

The row JSON keys, in order, are `tag`, `vr`, `name`, `value`, `vm`,
`depth`, `creator`, `clipped`, `bulk`, `kind`. The first four keep their
names, meanings and order, so the existing serialisation prefix is
unchanged. `keyword` serialises as `name`, `kind` as one of the strings
`element`, `section`, `depth-cap`, `row-cap`, `notice`. `vm` serialises
as a number or `null`. The serialisation is hand-written in
`metadata_rows_json`, the pattern of `conformance_json`.

Marker and notice rows, all with `vr` empty and `vm` null:

```text
kind        tag                             value
row-cap     ""                              "further elements omitted"
depth-cap   <truncated element path>        "deeper elements omitted"
section     ""                              "File Meta Information"
notice      the (0008,0005) element's       a fixed sentence naming the
            path, the bare tag at top       class of the refusal
            level
```

The section marker is emitted once, first, only when the file meta part
holds at least one element. Marker rows are rows: they occupy the one row
vector, are counted by the same guard, and can bring the walk to the cap.
When the walk is at `MAX_HEADER_ROWS` rows and more rows would follow,
the `row-cap` marker is appended once as the final row, which is
today's observable shape of 4096 data rows plus one marker row.

The decode exports, in `crates/ocelli-wasm/src/remote.rs` under the
decode-worker feature, following the `decode_staged` and `sample_ptr`
pattern of F-202's Scope item 1:

```text
metadata(study, series, instance) -> Result<u32, String>
    // the row JSON byte length, or a named refusal
metadata_ptr() -> u32
    // address of the row JSON bytes
release_metadata() -> u32
    // frees the row JSON buffer after the copy-out
```

`metadata` refuses `not-staged` when no instance is staged, then
re-checks the kept UID triple against the three expected arguments and
refuses `wrong-uid` before the walk, exactly as `decode_staged` does
(F-202 plan 1159 to 1161). The two refusal codes join F-202's refusal
vocabulary in `remote.rs` (F-202 plan 1107 to 1109). Their sheet
sentences are registered beside the sheet's other messages in
`page.html`: `not-staged` reads "no instance is staged in the decode
worker", `wrong-uid` reads "the staged instance is not the one
displayed", and the pending-request refusal of round 2's D6 reads "the
rows could not be read. Display again and reopen the sheet." The walk
then streams its rows into one held `String` and the returned length is
its byte length, with no intermediate `Vec`. The decode worker copies
the bytes out with the landed `exportDecodedFrame`
(`packages/core/src/bulk.ts:401` to `:412`), calls `release_metadata`,
decodes UTF-8, and answers the page with `self.postMessage` carrying one
envelope. The worker's `metadata` handler refuses with the D6 sentence
instead of calling any export when the instance has trapped, on the same
no-further-export rule F-202's R6 sets.

```text
{ kind: "metadata", requestToken, generation, study, series, instance,
  parseCount, rows }
```

`rows` is the row JSON as a string, and the page parses it once with
`JSON.parse`, the one parse path the local route's `response.json()`
already has. No ArrayBuffer travels from the worker to the page, which
holds F-202's AC12 invariant. `parseCount` is read from the live wasm
record after the walk: the worker calls
`exportDecodedFrame(wasm, facts_ptr(), 76)` and reads the `parse_count`
field at offset 68 of the 76-byte record (F-202 plan 1208 to 1210),
which metadata refreshes from the actual live parse-helper counter into
that record immediately after the walk and before returning. The counter
is incremented inside the single parse helper (F-202 plan 258 to
260), so a walk-time re-parse would be visible. The worker-held facts
copy is not the source. `generation` is the page's remote generation
token, F-202 plan 1727's "One remote generation token" owned by the
page's remote setter (round 2's S6). The envelope is built only after a
display, so the record exists. Its doc contract, like `headers_json`'s
(`preview.rs:4099`), is that neither the rows nor the envelope is ever
written to a log (round 2's S8).

The page owns a remoteHeadersTrapped flag for the current remote source
generation, set by the existing trap handler and cleared only on a fresh
successful worker respawn/stage. Inside openHeaders' activeViewport().remoteDisplayed branch, before posting,
check that flag only for the active viewport's matching remote source
generation: if set, show the registered D6 sentence and return without a
worker message or export. The trap handler resolves pending headerToken
requests locally with that sentence. Worker-side refusal is defensive only.

The page's local request path is unchanged. openHeaders gains one
branch before the `currentImage` read: when
`activeViewport().remoteDisplayed` is true, it posts
`{ kind: "metadata", requestToken, generation, study, series, instance }`
to the decode worker with `decodeWorker.postMessage`, where
`requestToken` is the just-bumped `headerToken`, `generation` is the
page's current remote generation token, and the triple is the displayed
instance's expected one, and it renders the reply after checking every
echoed field. The page checks the echoed `requestToken` against
`headerToken`, the echoed `generation` against the page's current remote
generation token, and the echoed triple against the expected triple the
page holds beside `vp.remoteDisplayed`, and drops the reply when any
check fails. When `remoteRelease` runs, or a decode trap is reported,
while a metadata request is outstanding, the sheet shows the registered
D6 sentence at once, and a reply that arrives afterwards is dropped by
the echo checks and never paints.

### Clipping and the worst-case JSON bound

The walker clips while formatting, per round 2's D3. It formats per item
from the `PrimitiveValue`'s items into the row's string: `Str` and `Strs`
items are trimmed with `trim_end_matches` (a slice, no allocation),
numerics and tags are written by per-item `Display`, and the sink stops
after `VALUE_CAP + 1` characters, so a multi-megabyte value is never
materialised whole. The trim happens before the count, so a 1024
character value plus one pad space carries no suffix. `to_str`,
`to_string` and `{}` are never called on a whole value, because
dicom-core's `to_str` joins the whole value
(`value/primitive.rs:577` to `:595`) and `Display` builds the whole
`String` through `seq_to_str` (`value/primitive.rs:4161` to `:4199`). A
source check in the fixture refuses those calls in `metadata_rows.rs`.
The value cap appends `" [truncated]"`. The creator field is data and is
clipped at 64 characters with no suffix, because a Private Creator is LO
and PS3.5 6.2 gives LO 64 characters maximum (round 2's BOUND).

The worst-case row JSON, recomputed for the bound:

```text
per level of path  "(GGGG,EEEE)" 11 + "[i]." up to 23 with a 20-digit
                   ordinal  = 34 characters, no escapable character
path               64 levels * 34 + 11 = 2187
value              1024 characters * 6 (each as \u00XX) + 12 suffix
creator            64 * 6
name               the longest alias in dicom-dictionary-std 0.10.0 is
                   63 characters, measured over its table this session
structure          keys, quotes, commas and digits, itemised at 128 per
                   row: the worst row is clipped, so bulk is false
per row worst      8918 characters
total worst        4097 rows * 8918 + 4096 separators + 2 brackets
                   = 36,541,144 bytes
```

The round 2 review computed 36,770,576 at a 64-character creator with a
12-character tag and a structure of about 127. This recompute uses the
11-character tag the `({:04X},{:04X})` spelling gives
(dicom-core 0.10.0 `src/header.rs:1028` to `:1031`) and itemises the
structure to 128, because a clipped row has `bulk: false`. The bound is
an upper bound over the caps, not a measurement.

Restated as peak linear-memory growth per request (round 2's BOUND): the
wasm instance reserves one exact-length String after a counting pass,
with request allocation at most the bound. The same walk first runs into a
byte-counting sink, then into String::with_capacity(exact). release_metadata
returns that allocation to the wasm allocator. Grown linear memory stays
reserved to the instance and is not returned to the operating system. The worker then makes
one copy in `exportDecodedFrame` (a fresh `ArrayBuffer` of at most the
bound, `bulk.ts:401` to `:412`), one in `TextDecoder` (at most the
bound's character count, engine-represented, droppable after the parse),
and hands the string to the page through the structured clone of
`postMessage` (one more copy), where `JSON.parse` builds the row array
beside it before the string is droppable. No copy is retained longer
than its stage needs.

### Compatibility

Additive JSON fields only, appended after the four existing keys.
`preview.rs`'s existing tests,
`headers_json_lists_the_window_and_hides_pixels` at
`examples/folder-viewer/tests/preview.rs:2187` and the direct comparison
at `:8374` to `:8380`, pass unchanged. `conformance.mjs` passes
unchanged. The page's `colSpan` moves from 4 to 5 with the new column
(`page.html:7102`) and the thead gains the VM column (`:981`). The
existing marker string `"further elements omitted"` is byte-identical,
and detection of it moves to `kind`. The crate's escaper is preview.rs
`json_string`'s rules ported byte for byte (`preview.rs:4182` to
`:4198`), with U+0085 and U+0008 fixtures pinning the `\u0085` and
`\u0008` spellings, so the local route's JSON bytes do not change
(round 2's S7, held by AC8).

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Headers sheet, local branch, `openHeaders` `page.html:7051` | `POST /headers` to `headers_json` `preview.rs:4104`, delegating to `metadata_rows_json` | `headerToken` guard, the 410 retry of `postHeaders` `page.html:2148` | The row table of the shown local file |
| Headers sheet, remote branch, after F-202 | the page posts `{kind:"metadata", ...}` with `decodeWorker.postMessage`, the decode worker answers `self.postMessage` from `remote.rs`'s exports | `requestToken` against `headerToken`, `generation` against the page's remote generation token (F-202 plan 1727, round 2's S6), the triple against the expected triple held beside `vp.remoteDisplayed`, all checked before paint | The row table of the staged instance |
| F-250 compare and copy | `MetadataRow`, `metadata_rows`, `metadata_rows_with_pixel_lengths`, the pub caps | future consumer, bound by the contract below | none in this story |
| `conformance.mjs` `examples/folder-viewer/tests/browser/conformance.mjs` | the sheet's Checks half, unchanged | F-225's evidence, badge and checks rows | unchanged rows and badge |
| Rust fixtures | `metadata_rows` | hand-computed rows citing PS3.5 6.1, 6.2, 6.4, 7.1, 7.5, 7.8.1 and the tree's PS3.6 transcription | red first, green after |

Ownership recorded: item ordinals are 0-based in the path and stay 0-based.
The conformance report's finding paths are 1-based by its own LLD
(`docs/lld/dicom-ingest.md:284` to `:285`), and the two conventions are
deliberately different and named in their own places. VM follows the
per-VR table. Selection is the active viewport's source at open time.
Conversion is the stored spelling, clipped at 1024 characters. State is
the token, the generation and the request token.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Sheet closed, local image shown, D or button | open | rows fetched, the table painted | a failed fetch shows the message row, the modal stays open |
| Sheet open, reply pending, Esc | close | `closeModal` bumps the token, a late reply is dropped | nothing painted after close |
| Sheet open over a remote frame, the staged instance released or replaced or its worker trapped while a metadata reply is pending | a stale generation, token or triple | the registered D6 sentence shows at once, and a late reply is dropped by the echo checks | no stale tree, the workers stay usable |
| Sheet open, the same file asked again | repeat open | the same rows, the 410 retry re-ensures the id once | unchanged behaviour |
| Sheet closed, nothing shown | D or button | `openHeaders` returns, nothing opens | no request |
| Remote frame shown, no instance staged or a different instance named | `metadata` | `not-staged` or `wrong-uid` refusal by name, the sheet shows its sentence | the workers stay usable for a following valid display |

Invariants spanning consumers: one sheet, one request in flight per
token. The remote branch never reads or posts a local file id, and the
local branch never touches the decode worker. A reply whose request
token, generation or triple no longer matches never paints. The opening
clear of the rows is existing behavior and is kept, so a failed open
shows the message and not the previous tree.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Held file id | `ensureFile` `page.html` | the `X-Ocelli-File` id | the 200 row reply | 410 retires the id, `postHeaders` re-ensures once and retries |
| Staged instance, its parse and the kept object | F-202's `stage_body`, edited by this story | the decode slot's generation | the first `decode_staged` after stage, per F-202's ownership row | `not-staged` or `wrong-uid` refusal, the workers stay usable, a later Display restages |
| Kept object's retained bytes | the stage-time edit: the Pixel Data header kept, its value emptied, the recorded length held beside it, the figure pixel_note reports, the fragment sum through `checked_add` for encapsulated data | the decode slot's generation, released with `release_body` | the walk reading it on request | the retained object is the parsed data set minus the Pixel Data value, bounded by the parse limit `decoded_dataset_max` (`parse.rs:219` to `:230`) less the recorded pixel length, plus the length as a `usize`. The parse limit's own doc warns it is not a heap-size guarantee, so the accept evidence is the AC16 and AC17 tests, not this bound alone |
| Row JSON buffer | `metadata` in the decode instance, one `String` streamed per request with no intermediate `Vec` | per request, no identity | the copy out in the decode worker, after which the worker calls `release_metadata` and the buffer is freed | a trap during the walk is caught by F-202's trap wrapper and reported, the D6 sentence shows, and no buffer is left held |
| Table DOM | `paintHeaderRows` | the token | `replaceChildren` plus the append loop | a late reply fails the echo checks and is dropped |

There is no metadata cache on the page. Every open fetches or asks again,
so validity is the token, the generation and the request token alone,
and an identical repeated request re-runs the walk. A refused request
never paints rows. The browser side has no allocation rule to break,
because the walk is not in the render loop, and the wasm side allocates
its row buffer per request outside any frame path.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | A synthetic Part 10 file with a two-level sequence lists every element: top-level rows at depth 0, item children at `"(gggg,eeee)[0].(gggg,eeee)"` with 0-based ordinals, a nested row's VR, keyword and VM, Pixel Data as a byte count row, one `kind:"section"` row first carrying `File Meta Information`, and a `kind` on every row. Hand-computed rows are written before the code | `crates/ocelli-dicom/tests/metadata_rows.rs`, written first and watched red, then the browser `metadata.mjs` local case reading `#header-rows` rows | A walker that drops nested rows, flattens without item ordinals, emits no kind, or a second projection written in JavaScript beside the Rust one | implementation, then integrated browser |
| AC2 | Every VM and text row of the tables above, asserted per row: a two-value DS `0.5\1.25` is VM 2 with the stored spelling preserved, an OB of 4 bytes is VM 1 with value `1\2\3\4`, an OW of 4 bytes is VM 1, an OF of 8 bytes is VM 1, an LT containing a backslash is VM 1 with the backslash in the text, a two-item SQ is VM 1 with value `2 items`, a zero-item SQ is VM 0 with value `0 items`, a present-empty PN element is a row with VM 0 and an empty value, a present-empty OB element is VM 0, binary included per PS3.5 6.4 (round 2's S2), an absent element yields no row, a pad-only two-byte PN `  ` is VM1 with empty displayed text, `(0009,0110)` with `(0009,0001)` present has creator empty, `(0001,0010)` and `(0007,0010)` never receive PrivateCreator, and a private creator `(0011,0010)` carries the value `ACME` and the name `PrivateCreator`, `(0011,1001)` has an empty keyword and the creator `ACME`, `(6001,0010)` is named `PrivateCreator` and never OverlayRows, `(6001,1010)` has an empty keyword and the creator resolved from `(6001,0010)`, and an UN element over 64 bytes reads as a byte note. Every value is hand-computed and cites its section | the same Rust fixture, asserted per row, plus the browser rows, plus the conformance fixture pinning no finding (not proving the VM helper), and cfg(test) metadata_rows unit rows (OB, Empty)->0, (OB,U8 four bytes)->1, (OW,U16 two words)->1 | Inventing a keyword for a private tag, naming `(6001,0010)` from the repeating-group lookup, counting an OW byte length as VM, counting an LT backslash as a separator, rendering a dash for VM, counting an empty OB as VM 1, or showing a row for an absent element | implementation |
| AC3 | A value of 1024 characters carries no suffix and 1025 plus one 0x20 pad (1026 encoded bytes) is clipped with the ` [truncated]` suffix after the kept characters, a value of 1024 characters plus two trailing pad spaces carries no suffix because the trim happens before the count (round 2's D3), an FD value whose items join past the cap is clipped without the whole join being built, a 64-byte OB element carries no byte note while a 66-byte OB element reads `66 bytes`, and the walker clips while formatting so a value larger than the cap is never stringified whole first | the Rust fixture asserting the boundary values 1024, 1025-plus-one-pad (1026 bytes), 1024-plus-two-pads (1026 bytes) and 64 and 66 bytes and the FD clip, plus a source check that `metadata_rows.rs` contains no whole-value `.to_str(`, `.to_raw_str(`, `.to_clean_str(`, `.to_multi_str(` or Display/to_string on PrimitiveValue, DicomValue or element. VR::to_string, per-item write! and escaper format! are allowed, plus the bound statement in Scope held by review | A silent drop of long values, an off-by-one cap, counting the pad space and wrongly appending the suffix, a whole-value `.to_str(`, `.to_raw_str(`, `.to_clean_str(`, `.to_multi_str(` or PrimitiveValue/DicomValue/element Display then truncate on a huge value, or copying bulk bytes into the table | implementation |
| AC4 | A synthetic SR-shaped tree ten levels deep walks in full with no marker, citing the derivation at `parse.rs:41` to `:59`. A `parse_part10` fixture of exactly 64 open sequences parses, because `parse.rs:527` admits 64, and walks with no marker (round 2's S3). An object nested deeper than `MAX_SEQUENCE_DEPTH`, built directly with the object builder because a parse refuses it, is followed at its deepest walked element by one `kind:"depth-cap"` marker row whose tag is that element's path and whose value is `deeper elements omitted`: when an SQ at depth 64 carries an item, the marker path has exactly 64 `[0].` segments. The marker is found by the filter | the Rust fixture with all three objects, counting the `[0].` segments, plus the browser case | Today's silent drop at `preview.rs:4239`, a cap still at 6, a parse at 64 open sequences refused, or a depth marker that hides rows the parse accepted | implementation, then integrated browser |
| AC5 | A Part 10 file whose file meta part holds M elements, M counted from `FileMetaTable::to_element_iter` (dicom-object 0.10.0 `src/meta.rs:860`) and computed by the fixture rather than hard-coded, plus one section row and 4095 minus M data-set elements, produces 4096 rows and no marker. One more element produces 4096 rows plus the `row-cap` marker as row 4097, emitted once. Marker rows count in the same vector and the same guard | the Rust fixture with both counts, plus a source check that no marker is detected by value equality | A silent stop at the cap, a marker repeated per row, a marker detected by value equality, or writing the guard as `<=`, which admits a 4097th data row and lands the marker at row 4098, red on the second fixture | implementation |
| AC6 | Values containing `"`, `<`, `&`, `\` and a newline render as text in the table cells | the browser `metadata.mjs` asserting `textContent` equality and that no child element was created inside a value cell | Building rows with `innerHTML` or a template that interprets values | integrated browser |
| AC7 | The filter matches tag, VR, name, creator and value text. With matches present, the counter reads `1 of n`, Enter and the next control walk forward through every matching row in order, Shift+Enter walks back, each stop highlights its row and scrolls it into view, and two rows with the same tag in different items are distinct stops | the browser `metadata.mjs` typing a tag that repeats across items and walking it | A filter with no navigation, or navigation that always lands on the first row with that tag | integrated browser |
| AC8 | The local keys retain names/order, with the explicit special Float/Double Float Pixel Data note change above. Existing non-floating behavior is unchanged, `headers_json_lists_the_window_and_hides_pixels` and the `:8374` comparison pass unchanged, and `conformance.mjs` passes with the badge and Checks intact | `bin/ocelli.sh test ocelli-dicom`, `bin/ocelli.sh test ocelli-wasm --features decode-worker` where applicable, `bin/ocelli.sh gate viewer-browser` | A transport rewrite that changes an existing key, drops the pixel-data note, or breaks the Checks sheet | implementation and integration |
| AC9 | After F-202: with a staged remote instance displayed in the active cell, D opens the sheet on the staged instance's rows through exactly one `metadata` message. No body is re-fetched, the network log records no new instance request, and the parse count is still 1 after two sheet opens. The count is read from the live wasm record after the walk, `exportDecodedFrame(wasm, facts_ptr(), 76)` at offset 68, because F-202 increments `parse_count` inside the single parse helper (F-202 plan 258 to 260 and 1171 to 1177), not from the worker-held per-frame facts copy (round 2's D5) | the browser `metadata.mjs` remote case over the synthetic upstream extended per F-202's tests section, asserting the envelope's `parseCount` is 1, plus a Rust assertion that `metadata` calls no parse helper, plus a Rust test that a `metadata` request answered after `stage_body` alone, with no decode, still reads 1 from the live record, where no per-frame copy exists. Assert the parse helper counter directly in that stage-only Rust case, not the record written only by decode_staged | A second parse on the metadata path, which the live record reads 2 and F-202's AC24 evidence fails, a count read from a copy materialised at decode time that cannot see a walk-time re-parse and does not exist before the first decode, a page-side re-fetch of the instance, or the local file's rows painted over a remote frame | implementation, then integrated browser, after F-202 |
| AC10 | A `metadata` request before any stage is refused `not-staged` by name, a request naming a different instance than the one staged is refused `wrong-uid` before the walk, the sheet shows each refusal's registered sentence, and the workers stay usable for a following valid display. A reply whose request token, generation or triple is stale is dropped. On a decode trap or a remote release while the current headerToken request is pending, the sheet shows the registered sentence "the rows could not be read. Display again and reopen the sheet." at once (round 2's D6). The trap case rides F-202's decode-trap-probe: display X normally, then Display again with F-202 AC25's trap armed after stage_body. The page trap handler resolves any pending sheet request and shows the registered sentence. Opening Headers after the trap posts nothing and shows that sentence directly. After the next Display respawns and restages, reopening the sheet shows rows Also trap remote cellA, activate local cellB and assert Headers still fetches/paints B's local rows, then return to A and assert page-owned trap refusal posts nothing. An older generation's trap flag cannot block fresh remote metadata. | the browser refusal and retry case, before and after a settled draw, the release-while-pending case, and the trap case over `decode-trap-probe`, plus the Rust refusal tests for both codes asserting an unwritten row buffer on the refusal | A refusal that poisons the worker, a walk that runs before the triple check and writes the buffer anyway, an export call on a trapped instance, a stale reply painted over the new tree, a pending reply dropped in silence, or a silent empty table | implementation, then integrated browser, after F-202 |
| AC11 | On the remote path the badge hides and the Checks section names the refusal sentence "Conformance checks run on local files. This frame comes from the DICOMweb server." with no story ID. On return to the local file the badge and Checks return | the browser `metadata.mjs` remote case asserting the badge's `hidden` and the Checks message | The local file's findings count shown over a remote frame, the defect class of `docs/sprints/CURRENT_SPRINT.md:51` | integrated browser, after F-202 |
| AC12 | The sheet is identical on every tier, because it reads attributes and no pixels | a source check that no sheet function reads a resolved tier or opens an adapter, plus the browser `metadata.mjs` run on the harness's resolved tier with identical rows, and the More tier sentence stating the tier independence | A tier branch anywhere in the sheet code, or a refusal on a resolved tier | integrated browser |
| AC13 | The More metadata section `more.html:484` to `:506`, the comparison row `:178`, the index entry `:234`, the tiers sentence at `more.html:521` and the parser-link sentence at `use.html:648` name the delivered workflow, its caps, the remote behaviour and the wasm module that now links the parser for the walk, against the reference's provider floor. The boundary demo sentence is resolved in the LLD | the More snapshot check and a read of the documents against the implemented behavior | A row claiming the reference's provider API surface, or the partial sentence left standing | integration and docs |
| AC14 | The decode module's budget record `ci/wasm-decode-size.json`, which exists from F-110 with `bytes` 16455 and `tolerance` 0.05, is re-measured and re-baselined once through the explicit decode accept path of F-202's AC11, raw and gzip, with the recorded cause and the operator's approval, measured on F-202's landed base. `DECODE_EXPORTS` and its test are updated for the three new exports `metadata`, `metadata_ptr` and `release_metadata`, and the render budget `ci/wasm-size-budget.json` is byte-identical | `bin/ocelli.sh wasm-decode`, which exists today at `bin/ocelli.sh:669`, and `scripts/pin_and_size_check.py --with-size` with the decode accept path, after F-202's record mechanism lands | A silent budget edit, a widened tolerance, an unapproved re-baseline, or an unchanged render record claimed as re-measured | build, after F-202, on the operator's approval |
| AC15 | A PN element `Öhrström^Sven` declared ISO_IR 192 is stored `c3 96 68 72 73 74 72 c3 b6 6d 5e 53 76 65 6e 20`, 16 bytes with the trailing 0x20 pad because `parse_part10` runs `OddLengthStrategy::Fail` (`parse.rs:305`), and displayed `Öhrström^Sven` because `to_str` trims the pad, and declared ISO_IR 100 it is stored `d6 68 72 73 74 72 f6 6d 5e 53 76 65 6e 20`, 14 bytes, and displayed the same way, both per PS3.5 6.1.2 (round 2's D1). When a declared set was not applied, one `kind:"notice"` row follows that `(0008,0005)` element's row at its own path: a multi-term set with no ISO 2022 term, an ISO 2022 multi-term set whose notice says "code extensions not applied", or a non-empty unknown first term each produce the notice with its own fixed sentence, and a single applied set, a single-term ISO 2022 code and an empty first term produce none (round 2's S4). A notice inside an item is emitted at the nested path | the Rust fixture with both hand-computed byte spellings, the three notice triggers, the applied single-term cases and the nested case, plus the browser rows | A walker that is silent where dicom-rs is silent, which is below the dcmjs floor, a notice on a single-term ISO 2022 code that dicom-rs applies, a notice that echoes the declared value, or an unpadded fixture that the parse refuses | implementation, then integrated browser |
| AC16 | After the stage-time edit, the decode module's kept object for a staged instance keeps the Pixel Data header with an empty value, and the recorded byte length matches the element's length before removal, the figure pixel_note reports, the fragment sum through `checked_add` for encapsulated data (round 2's D4). Second half, round 2's S5: F-202's native and encapsulated decode fixtures are re-run after the removal and pass, because `open_frame` takes `&ParsedDicom` (`frame_open.rs:365`) and the decode reads the body's part ranges | a Rust test on the edited `stage_body` walking the kept object and asserting the empty value and the recorded length, plus F-202's native and encapsulated decode fixtures re-run green | A kept object that still carries the pixel bytes, duplicating them beside the body, a Pixel Data element dropped whole so the row disappears, or a recorded length taken after removal | implementation, after F-202 |
| AC17 | For the same instance, the local route's row JSON and the decode route's row JSON are byte-identical, for a native instance and for an encapsulated instance: `metadata_rows_json(object)` equals `metadata_rows_json_with_pixel_lengths(object_without_pixel_value, &PixelValueLengths { pixel: Some(recorded), float: None, double: None })` (round 2's D4) | a Rust fixture in `crates/ocelli-dicom/tests/metadata_rows.rs` over both shapes, asserting byte equality of the two JSON strings | A wrong VM on an emptied Pixel Data row, or a walker that renders the kept object's emptied Pixel Data as `0 bytes`, a recorded length taken after removal, or a note figure that is not pixel_note's own | implementation, with the remote half after F-202 |
| AC18 | On the remote path no patient value reaches the console or the page's error surface: the synthetic staged instance plants sentinel patient values, and after opening the sheet over it, the captured console messages and `pageerror` events contain none of them (round 2's S8) | the browser `metadata.mjs` remote case wiring `console` capture and `window.onerror`, asserting the sentinels appear in no logged line | A `console.log` of the rows, the envelope or a refusal that embeds a value, which is the contract `preview.rs:4099` states for `headers_json` | integrated browser, after F-202 |

Rows AC1 to AC5 and AC15 are written before the code and
mutation-killed: deleting the depth marker row, miscounting VM as a byte
length, clipping at 1023, counting the pad space as a kept character, or
writing the guard as `<=` turns the named test red. AC17 is written with
the remote half and killed by rendering the emptied Pixel Data as
`0 bytes`.

## Approach

The smallest implementation in the transcribed source, in build order.

1. **The fixture first.** Extend the builder set of
   `crates/ocelli-dicom/tests/metadata.rs` (`explicit_element`,
   `long_explicit_element`, `item`, `file_meta`, `part10`) in a new
   `metadata_rows.rs` with the hand-computed rows of AC1 to AC5 and
   AC15, watch them fail.
2. **The crate module.** `crates/ocelli-dicom/src/metadata_rows.rs`
   carries the walk that `preview.rs:4144` to `:4424` holds today:
   `MetadataRow`, `rows_json`, `push_dataset`, `push_row`, `capped`,
   `tag_text`, `clip_text`, `meta_text`, `dataset_text`,
   `bulk_if_large`, `bulk_if_large_primitive`, `primitive_note`,
   `pixel_note` and `primitive_len`, and it adds `vm`, `depth`,
   `creator`, `clipped`, `bulk` and `kind`, the depth marker, the
   section marker and the notice. The VM rules are one crate-private
   function, `pub(crate)`, that conformance.rs's `value_count`
   (`conformance.rs:916` to `:927`) delegates to, with the zero-length
   row first (round 2's S2). `json_string` stays in `preview.rs`
   serving its two call sites, and `metadata_rows.rs` carries its own
   crate-private escaper and tag speller: the escaper is preview.rs
   `json_string`'s arms (`preview.rs:4186` to `:4194`) ported byte for
   byte (round 2's S7), the pattern `conformance.rs` already uses with
   `json_string` at `:2077` and `tag_text` at `:2119`, though
   conformance.rs's own escaper is serde_json-backed and is not the
   source. No new pub escaper enters `lib.rs`. The three
   cap constants move as `pub`. The walk is one function over a sink,
   instantiated twice: the `Vec` collector behind `metadata_rows` and
   `metadata_rows_with_pixel_lengths`, and the JSON writer behind
   `metadata_rows_json` and `metadata_rows_json_with_pixel_lengths`, so no
   `Vec<MetadataRow>` is built on a JSON path. `push_field`,
   `push_number`, `text_or_empty` and `optional_u32` stay in
   `preview.rs`, because the facts and measure routes call them at
   `preview.rs:3463` to `:3489` and they are not part of the walk. The
   export line goes in `crates/ocelli-dicom/src/lib.rs` beside the
   metadata exports at `lib.rs:49` to `:52`.
3. **The local route.** `headers_json` becomes parse plus
   `metadata_rows_json`. Nothing else in the file changes.
4. **The page, local half.** The thead gains the VM column, the cells
   gain indentation from `depth`, non-element kinds render as
   full-width rows, the filter keeps its substring rule over tag, VR,
   name, creator and value, and the counter, prev, next and Enter
   handlers are added. `showHeaderMessage`'s `colSpan` becomes 5.
5. **The browser suite, local half.** A new
   `examples/folder-viewer/tests/browser/metadata.mjs` writes the
   synthetic file into a temporary folder with `shortEl` and `longEl`
   from `tools/bench/src/viewer_work.mjs:185` to `:207` plus a small SQ
   and item builder, opens the viewer on it, and asserts AC1 to AC8 and
   AC15's browser rows. Registered in `bin/ocelli.sh` under
   `viewer-browser` with two edits, one line in the suite description at
   line 70 and one node line inserted before `launcher.mjs` in the arm
   at 250 to 256.
6. **After F-202 lands: the remote half.** `remote.rs` gains the three
   exports and the two refusal codes, `stage_body` gains the kept
   object, the Pixel Data header retained with its value emptied and
   the recorded length held beside it, `decode-worker.js` gains the
   `metadata` message handler and the envelope, with the trap-state
   refusal of AC10, the page gains the remote branch reading
   vp.remoteDisplayed, the page-owned trap check and the echo checks. The
   metadata export refreshes facts offset68 from the live counter after
   its walk, so a mutation that reparses is observable without decoding
   again. metadata.mjs gains
   the remote cases over the extended synthetic upstream. The budget is
   re-baselined on the operator's approval. The envelope's
   `parseCount` is read from the live wasm record after the walk,
   `exportDecodedFrame(wasm, facts_ptr(), 76)` at offset 68 (round 2's
   D5), and the buffer is freed by `release_metadata` after the
   copy-out.
7. **The tooling.** `DECODE_EXPORTS` in `scripts/pin_and_size_check.py`
   gains `metadata`, `metadata_ptr` and `release_metadata`, and
   `scripts/tests/test_pin_and_size_check.py` asserts the new list.

Rejected alternatives, recorded so they stay rejected.

- **A JavaScript projection in the page** beside the Rust one. Two
  walkers drift, and the browser tests would then assert a projection
  the native route does not use. Rejected for the same reason F-202's
  S4 rejected a second colour recipe.
- **Walking the typed `MetadataSet`** instead of the parsed object. The
  typed projection of the viewer skips pixel data
  (`preview.rs:2104` to `:2127`), so the sheet would lose the
  byte-count row, and the keyword would need a second lookup. The typed
  model keeps its own tests and its QIDO role.
- **`MetadataSet::from_object` for the sheet.** It delegates to
  `from_data_set` (`metadata.rs:69`, `:109` to `:118`) and refuses the
  whole set on encapsulated pixel data through the `PixelSequence` arm
  at `metadata.rs:281` to `:283`, which is the abort the earlier draft
  named. The row walk is per row instead, which is why the per-row
  question resolves without a new provider policy.
- **A re-parse on the `metadata` request** from the staged body slot. It
  would raise F-202's `parse_count` and fail its AC24. Rejected.
- **Keeping the full parsed object including Pixel Data alive in the
  decode instance.** The retained pixel bytes would duplicate the body
  the slot already holds. The kept object keeps the Pixel Data header
  with its value emptied and the recorded length held beside it
  (round 2's D4), because the decode reads from the body's part ranges,
  and AC16 and AC17 hold the bound.
- **A `pub metadata_element_text`.** The earlier draft exposed a
  per-element text function for F-250. Round 2's D8 rules F-250 compares
  clipped and bulk values through dicom-object equality on the element's
  value, declared not to be a second text projection, and reads ordinary
  row text from the rows themselves, so the function is redundant and is
  dropped.
- **A `Vec<MetadataRow>` built before serialising on the wasm path.**
  Round 2's BOUND names the peak linear-memory growth per request as the
  bound, so the JSON writer formats each row as the walk yields it, with
  no intermediate `Vec`.
- **Moving `json_string` into the crate as `pub`**, the earlier draft's
  move for the second caller at `preview.rs:3666`. Rejected: the
  escaper is per module and private, as `conformance.rs` already does,
  and no pub escaper is added.
- **A nested DOM tree with lazy expansion.** Heavier for 4096 rows,
  and the flat table with paths is the sheet's existing shape. The
  indentation and markers deliver the recursive reading.

## Dependencies, write ownership and resources

The shared VM helper also writes crates/ocelli-dicom/src/conformance.rs and
crates/ocelli-dicom/tests/conformance.rs. Both are explicit write-set paths.


Declared dependencies: F-225 done, F-245 integrated at `ac962c64`, F-202
approved and not built.

**What waits on F-202 landing**, exactly:

- The `vp.remoteDisplayed` field and the routing table the remote branch
  reads (F-202 plan 2569 to `:2571` and the round 5 D sentences).
- The decode worker's message set and the page's port, which the
  `metadata` message joins (F-202 Scope item 2, message set at plan
  lines 1252 to `:1253`). The `MessageChannel` joins the decode worker
  to the render worker, the page posts `metadata` with
  `decodeWorker.postMessage` and the decode worker answers with
  `self.postMessage`.
- The kept parsed instance the walk reads, which this story adds by
  editing F-202's landed `stage_body` and its ownership row (F-202 plan
  1722) per the D3 ruling. The walk then runs on request against the
  kept object, and AC9's parse-count assertion is unchanged, because
  the stage-time edit still calls no per-request parse.
- The decode module and its budget record, which the three exports grow
  (F-202 AC11 mechanism).
- The synthetic upstream extension in `dicomweb.mjs` that serves staged
  bodies (F-202 tests section), which the remote browser cases build on.

**What does not wait**: the crate module, its fixture, the local route
delegation, the page's local half and the browser local cases. They land
against the tree as it is.

**Source-level write set**, in two halves.

Local half: `crates/ocelli-dicom/src/metadata_rows.rs` (new),
`crates/ocelli-dicom/src/lib.rs` (one export block),
`crates/ocelli-dicom/tests/metadata_rows.rs` (new),
`examples/folder-viewer/src/preview.rs` (the walk leaves, `headers_json`
delegates, the three constants move),
`examples/folder-viewer/src/page.html` (the sheet region only),
`examples/folder-viewer/tests/browser/metadata.mjs` (new),
`bin/ocelli.sh` (the two registration edits),
`examples/folder-viewer/tests/preview.rs` (additive assertions).

Remote half: `crates/ocelli-wasm/src/remote.rs` (F-202's module, the
three exports, the refusal codes and the stage_body edit),
`examples/folder-viewer/src/decode-worker.js` (F-202's file, the
`metadata` handler and the envelope),
`examples/folder-viewer/src/page.html` (the remote branch),
`examples/folder-viewer/tests/browser/metadata.mjs` (remote cases),
`examples/folder-viewer/tests/browser/dicomweb.mjs` (the upstream
extension), `scripts/pin_and_size_check.py` (`DECODE_EXPORTS`),
`scripts/tests/test_pin_and_size_check.py` (the new list),
`ci/wasm-decode-size.json` (through the accept path).

**Files that cannot have concurrent writers.** `page.html` is the
sprint's shared file. F-202 owns the routing table and the remote state
machinery in it. This session's search over `.claude/plans/`,
excluding F-273-design.md by name, shows F-202, F-245, F-247, F-248,
F-250, F-263, F-265, F-274, F-275, F-279 and F-280 naming `page.html`,
and F-246 also naming it, so the file is treated as contended for
the whole sprint regardless. F-249's page edits are the modal and sheet
region and `openHeaders`, and the remote half is ordered after F-202's
landing, with the implementer re-reading every cited line on the new
base, as F-202's lead amendment requires of its own implementer.

`preview.rs` is shared with F-202's shared-resolver extraction, F-265's
`inspect_json` waveform field, F-250's compare route and F-279's review
hygiene edits. F-250 and F-279 name both `page.html` and `preview.rs`
in their current plans, counted this session, so both files are
contended for the sprint and F-249's edits to them are ordered per the
sprint plan. F-202's extraction edits the resolver region and not the
walk region, but both change the file, so the local half is ordered
after F-202's extraction lands or coordinated with it.

The decode module's files are contended with F-265 and F-248. F-265's
write set names `crates/ocelli-wasm/src/remote.rs` (the stage body
branch), `examples/folder-viewer/src/decode-worker.js` (the ECG
handlers), `crates/ocelli-dicom/src/lib.rs` (one module line) and
`ci/wasm-decode-size.json` (re-baselined once). F-248's write set names
`page.html` and names `remote.rs` and `ci/wasm-decode-size.json` inside
its open question option (b), so its contention is conditional on that
answer. `DECODE_EXPORTS` in `scripts/pin_and_size_check.py` is touched
by every story adding decode exports, F-265 among them. `bin/ocelli.sh`'s
`viewer-browser` arm is shared with every story registering a suite,
F-265's among them, and the registration is the two edits named above.
`more.html`, `use.html` and `README.md` are shared user-facing documents
edited last, per implement-feature section 7.

**Exclusive resources.** The browser suites run serially under
`viewer-browser`. No GPU resource is needed. No adapter is opened by any
path in this story.

**Order.** Fixture, crate module, local route, page local half, browser
local half, then the remote half after F-202, then the budget on the
operator's approval, then the documents. For the decode budget the order
across stories is F-202, then F-265 or F-249 whichever lands first with
its re-measure through the accept path, then the second story's
re-measure on top, so each accept is measured on the tree it lands on.

## Verification and evidence reuse

Focused checks while implementing, exit codes read from the commands
themselves:

```bash
bin/ocelli.sh check ocelli-dicom
bin/ocelli.sh test  ocelli-dicom
bin/ocelli.sh clippy ocelli-dicom
bin/ocelli.sh check ocelli-wasm   # remote half only
bin/ocelli.sh test  ocelli-wasm --features decode-worker
npm run lint
npm run typecheck
bin/ocelli.sh gate prose
```

Final required profile: the feature profile on the final staged
integration tree, plus `bin/ocelli.sh gate viewer-browser` for the
browser rows and, in the remote half, `bin/ocelli.sh wasm-decode` and
the decode accept path for AC14. The `wasm` gate already runs
`test_pin_and_size_check.py` (`bin/ocelli.sh:315` to `:320`), so the
`DECODE_EXPORTS` edit is checked there.
`examples/folder-viewer/tests/` runs in the test gate as today. AC10's
trap case runs under the arming setting with the decode-trap-probe build
that the viewer-browser job builds before the suites, on F-202's S2
mechanism, and answers 404 unarmed.

Evidence identity: the Rust fixture's file bytes are built by the test
and carry their own SOP Instance UID, so no corpus or patient bytes are
involved anywhere in this story. The browser cases run against the
release viewer build the `viewer-browser` arm builds.

What invalidates evidence: any change to the row JSON keys, the marker
strings or the sheet's functions after the browser run. Any change to
`remote.rs` after the decode budget's accept. A page.html change from
another story landing between F-249's browser run and its verification
invalidates the browser evidence and requires a re-run, which is the
shared-file rule above.

Performance: no bench subject covers the sheet, the walk or the remote
stage, checked against `tools/bench/subjects.json` this session, which
holds 18 subjects and none for metadata. No new performance axis is
claimed, so no subject row is added and no benchmark runs. The walk is
bounded by the row, depth and value caps, which the fixture measures at
its boundary values. If the implementer wants to claim a stage-time cost
figure, HLD 26's rule applies and a subject row must exist first, which
is out of scope here.

A missing observation is recorded as missing, never as a pass. The
remote rows of AC9, AC10, AC11, AC14, AC16, AC17 and AC18 are not
evidence until
F-202 has landed and the cases have run.

## Boundary and tier

- wasm-bindgen: ocelli-wasm only. The three metadata exports sit in
  `crates/ocelli-wasm/src/remote.rs` under the decode-worker feature.
  No other crate gains an edge to wasm-bindgen.
- Pixels across the boundary: no. Rows name pixel data as a byte count.
  No pixel byte is serialised, copied or posted. The kept object holds
  no Pixel Data value, per AC16.
- Render-loop allocation: none. The walk runs on sheet open or on one
  `metadata` message. The row buffer is one `String` per request, no
  intermediate `Vec` on a JSON path, outside any frame path, bounded by
  the worst-case bound in Scope and freed after the copy-out by
  `release_metadata`, which is the same shape as the sheet's existing
  per-open fetch.
- unsafe: none. No new unsafe site. The two permitted files are
  untouched.
- Tier A (WebGPU): not applicable. The sheet reads attributes and no
  pixels, and the same rows are served on every tier, the reasoning of
  the conformance section's tier sentence at `more.html:521`.
- Tier B (WebGL2): not applicable, same reasoning.
- Tier C (CPU): not applicable, same reasoning. The browser never
  refuses because GPU stack drawing is unavailable, and a resolved tier
  changes nothing in the sheet.

All three rows are answered. The tier-independent observable AC12
asserts that the sheet's rows are identical and no tier branch exists
in the sheet code.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | AC1 to AC5 and AC15's hand-computed rows, written before the code and mutation-killed, citing PS3.5 6.1.2 for the character sets, PS3.5 6.2 for the VR spellings and text rules and the LO 64-character maximum, PS3.5 6.4 and 7.5 for the multiplicity table, PS3.5 7.8.1 for the private creators, PS3.5 7.1 for the stored multi-value text and padding, and PS3.6 Table 6-1 through the tree's own transcription at `conformance/vm.rs:1` to `:6` | `crates/ocelli-dicom/tests/metadata_rows.rs`, builders beside `tests/metadata.rs:28` to `:120` |
| conformance | The empty OB case, round 2's S2: an empty OB element raises no finding, because a blank primitive is skipped before `value_count` (`conformance.rs:843` to `:846`) and `check_vm` refuses a measured 0 (`conformance.rs:961` to `:963`), and the shared VM function returns 0 for it | `crates/ocelli-dicom/tests/conformance.rs` |
| unit | The cap marker emitted once, the depth marker's path field, the infallible walk, the keyword empty for unknown and private tags, the notice triggers, the delegation of `headers_json`, the `not-staged` and `wrong-uid` refusals, the stage-time kept object without a Pixel Data value, the byte-identical AC17 pair, and the parse-count echo in the remote half | the same fixture file, `examples/folder-viewer/tests/preview.rs`, and `crates/ocelli-wasm/src/remote.rs` `#[cfg(test)]` |
| behavioural browser | AC1, AC3 to AC8 local, AC15's browser rows, AC4's browser case, AC9 to AC11 and AC18 remote, AC12, through the real page and the real built modules (round 2's N4) | `examples/folder-viewer/tests/browser/metadata.mjs`, registered in `bin/ocelli.sh` under `viewer-browser` before `launcher.mjs` |
| existing suites | AC8, the unchanged local behavior and the Checks half | `examples/folder-viewer/tests/preview.rs`, `examples/folder-viewer/tests/browser/conformance.mjs`, `npm run test` |
| budget | AC14, the decode module re-measured raw and gzip through the accept path on the operator's approval, the render record byte-identical, `DECODE_EXPORTS` and its test updated | `ci/wasm-decode-size.json`, `scripts/pin_and_size_check.py`, `scripts/tests/test_pin_and_size_check.py`, `bin/ocelli.sh wasm-decode` |

`fixture` is mandatory for the multiplicity and cap arithmetic and is
present. The standard is not in the tree, so each hand-computed value
cites the section through the ruling's citation and the tree's own
transcription of it (`metadata.rs:1` to `:5`, `conformance/vm.rs:1` to
`:6`, `conformance.rs:302` and `:305`, `parse.rs:41` to `:59`,
`frame_open.rs:200` to `:209`), and the plan says so rather than
claiming to have read a copy of PS3.5.

## Parity surface covered

No row of `docs/hld/B-parity-surface.md` names a metadata browser. The
appendix's only metadata mention is the 6,395-line count of the
reference's metadata package at `B-parity-surface.md:33`. The reference
floor this story meets is the one transcribed above: full metadata of
the displayed instance, keyword, VR and values, nested sequences
order-preserved, from any source. The More row of AC13 makes the
qualified comparison and names the departures: no provider API, no
naturalized JSON surface, presentation caps of 4096 rows, depth 64 and
1024 characters, and no BulkDataURI fetch.

## Deviations

None. The `metadata` message transfers no buffer, so section 24's
transfer lines are not departed from. D-34 and D-35 are F-202's rows,
already recorded in `docs/hld/DEVIATIONS.md`, and this plan adds none.

## LLD impact

- `docs/lld/public-api.md:589` to `:590`: the metadata browser sentence
  becomes the delivered shape, page-local to the folder viewer, with the
  boundary demo panel sentence resolved by name, following F-205's
  preferences precedent.
- `docs/lld/dicom-ingest.md`: the `/headers` route note gains the walk's
  new home in `ocelli-dicom`, the additive fields, the kind
  discriminator and the markers.
- `docs/lld/dicomweb.md`: after F-202's landed notes, the staged
  instance's `metadata` message, its envelope, its refusals and the
  stage-time kept object, one paragraph beside the worker section.

`/complete-feature` step 9 makes these edits.

## User-facing documentation impact

- `README.md` step 8, `:502` onward: the Headers paragraph gains the VM
  column, the search navigation, the visible caps and the remote
  behaviour sentence.
- `examples/folder-viewer/src/more.html`: the metadata section `:484` to
  `:506`, the comparison row `:178`, the index entry `:234`, the tiers
  sentence at `:521`, which changes because a wasm module now links the
  parser for the metadata walk.
- `examples/folder-viewer/src/use.html`: the conformance chapter's
  parser-link sentence at `:648`, which says no wasm module links
  `ocelli-dicom` yet and becomes false for the decode module after the
  remote half, so it is updated to name what the decode module links and
  that the conformance report still runs in the local process. The
  chapter otherwise keeps its shape. `grep -c -i 'headers'` over the
  file returns 1 today, at that sentence.

Implement-feature section 7's search runs over all three documents for
every name the story adds, renamed or changed.

## What F-250 binds to

F-250 is designed on top of this plan. The following contract is what
its plan and implementation bind to. Changes to these points are
changes to this plan first.

1. **The public Rust contract in `ocelli-dicom`.** `MetadataRow`,
   `metadata_rows`, `metadata_rows_with_pixel_lengths(object, &PixelValueLengths)`,
   `metadata_rows_json`, `metadata_rows_json_with_pixel_lengths`, and the
   three `pub` cap constants `MAX_HEADER_ROWS`, `VALUE_CAP`,
   `BULK_TEXT_CAP`, so F-250's compare reuses the one walker and never
   grows a second projection. `metadata_element_text` is dropped as
   redundant (round 2's D8).
2. **The row key.** The 0-based path spelling in `tag` is frozen as the
   key's spelling. A private element keys on (group, creator,
   `eeee & 0xFF`) (round 2's D9): the creator names the block, so the
   low byte distinguishes within it, and the same substitution applies
   at every private path segment, children of private sequences
   included. A missing creator keys as creator "" with the raw block
   byte `eeee >> 8` carried beside it, because two creator-less elements
   in different blocks would otherwise collide. The same private address
   under different creators is not the same element. Private Creator
   declarations themselves key by (group, their own creator value), so
   swapped reservations still match. The odd-group tests create the creator
   declaration before its payload rows.
3. **The kind discriminator.** `kind` is public with the five values
   `element`, `section`, `depth-cap`, `row-cap`, `notice`. F-250 never
   compares or copies marker and notice rows, and a side truncated at
   the row cap is detectable by the `row-cap` marker being its final
   row.
4. **Clipped and bulk.** `clipped` and `bulk` are public booleans. The
   declared compare rule, per round 2's D8: for clipped and bulk values
   F-250 compares stored values through dicom-object equality on the
   element's value, which is declared not to be a second text
   projection, so an LT differing after character 1024 and an OB over 64
   bytes compare correctly. For ordinary rows F-250 compares the text as
   shipped in the row, which is the trimmed spelling, and the untrimmed
   spelling is not retained anywhere.
5. **Present-empty and absent.** A present-empty element is a VM 0 row
   with an empty value, and an absent element yields no row. AC2
   asserts both. A pad-only two-byte PN parses as Strs(["  "]), remains
   VM1 and displays empty text. F-250 compares VM too, so this differs from
   a VM0 present-empty row even though both display empty text.
6. **The page contract.** The sheet's table body is `#header-rows`, the
   filter input is `#filter`, the column order is Tag, VR, Name, VM,
   Value, `paintHeaderRows` is the painter, and `headerRows` is the row
   array (round 2's N3): the Name cell shows the creator when the
   keyword is empty, `showHeaderMessage`'s `colSpan` is 5, and a `td`
   collapses leading spaces, so a stored spelling with leading spaces
   renders collapsed. F-250 reuses the row data and filter, and renders its own comparison
   table rather than extending or invoking the five-column painter.
7. **The caps.** F-250 inherits the depth cap `MAX_SEQUENCE_DEPTH` (64)
   and the row cap 4096 from the same constants, and inherits the
   marker rows that report them.
8. **The notice row.** The character-set notice row is part of the row
   list wherever the unapplied declaration sits, top level or nested in
   an item, at that declaration's own path (round 2's S4), so F-250's
   compare can flag an undecoded side by its presence at any depth.
9. **Remote ownership.** F-249 owns the Headers sheet over a remote
   frame through AC11. F-250 refuses a compare with a remote side by
   name, with its own sentence, and never posts a compare request to
   the decode module.

## Open questions

The decode re-baseline was authorized on2026-11-14 through its explicit
accept path, measured on F-202's landing base. No operator question remains.
The earlier alternatives below are historical rationale, not a new approval
request. AC9,AC10,AC11,AC14,AC16,AC17's remote half andAC18 still need actual
implementation evidence after F-202.


**Historical operator question, answered on2026-11-14.**

1. **The decode budget re-baseline, per D9, restated per round 2's S9.**
   The cause, named for the accept path, has two branches. If the decode
   build already links the dictionary alias table, likely through
   F-202's `by_tag` keyword lookup, the cost is the walker's own code
   only, measured at accept. The likely retention route is
   ImplicitVRLittleEndianDecoder<StandardDataDictionary> in dicom-encoding
   0.10.0 src/decode/implicit_le.rs, retaining the ENTRIES table. D-35 already
   allows dicom-dictionary-std. Otherwise the alias strings are added: measured this
   session at 125,838 bytes over 5,344 entries in dicom-dictionary-std
   0.10.0 (`src/tags.rs`). Either way the growth is measured, not
   guessed, at accept time on F-202's landed base, and the accept
   records which branch held. Options: approve the re-baseline through
   the explicit accept path, or defer the remote half of the sheet
   until a later decision, which historically left AC9 to AC11,AC16,AC17's remote half andAC18
   unevidenced. Affected AC: AC14. Deferral cost: the remote metadata
   rows stay unavailable, and the More row must say so. Decision owner:
   the operator, at approval. `--accept-size` is never run, only the
   decode accept path.

**Cleared by the lead's rulings of this round.** Recorded with their
answers so the approval can see what was closed.

2. **The remote reply carrier.** Closed per S7 and open question 1: the
   reply is a string inside the envelope, parsed once by the page, with
   the envelope fields `kind`, `requestToken`, `generation`, `study`,
   `series`, `instance`, `parseCount`, `rows`.
3. **The stale-reply guard.** Closed per OQ2: the envelope echoes the
   generation, the UID triple and the request token, and the page
   checks all three against `headerToken`, the expected triple held
   beside `vp.remoteDisplayed` and the page's remote generation token
   (round 2's S6) before painting.
4. **The Checks refusal on the remote path.** Closed per OQ3: the badge
   hides and the Checks section names "Conformance checks run on local
   files. This frame comes from the DICOMweb server." with no story ID.
   Running `check_conformance` in the decode module is a proposed
   follow-up story, filed when the operator wants it, not part of this
   one.
5. **The depth cap.** Closed per D10 and open question 4: the cap is
   `MAX_SEQUENCE_DEPTH` (64) with the visible marker, and the 4096-row
   cap bounds the output.

**Decided locally, owner the plan, revisable by the coordinator at
approval at no cost.**

6. **The row-cap marker keeps its exact string** `further elements
   omitted`, with no appended count. Nothing else in the tree compares
   it. The only comparison in the whole codebase is the walker's own
   dedup check, which moves to `kind` under round 1's S2, so the string
   is kept byte-identical purely as the additive compatibility choice,
   and no AC needs the count. Affects AC5 and AC8.
7. **The sheet keeps its visible name Headers.** The allocation note
   says this story extends the existing Headers rather than replacing
   it, the conformance badge and Checks live on the sheet, and README
   step 8 and the D key tooltip name it Headers. The metadata browser
   name lives in the More section and the LLD, as it does today.
   Affects AC13 and the documentation section.
8. **The creator field is clipped at 64 characters with no suffix**,
   because it is data, a Private Creator is LO and PS3.5 6.2 gives LO 64
   characters maximum (round 2's BOUND), and the page shows the creator
   in the Name cell when the keyword is empty. Affects AC2, AC7 and the
   worst-case bound.
9. **The notice row's sentences are fixed strings** naming the class,
   one per trigger, with no declared value echoed. The exact wording is
   an implementation choice held to that rule. The code-extension
   sentence is fixed by round 2's S4 as "code extensions not applied".
   Affects AC15.
