# F-250 review, final tree pass 1 (completed)

**Reviewed**: `sprint/s48` HEAD `57008d7d`, tree `328e0879`, the story material landed in the integration commit `11ff810a`. `git diff a72a1261 11ff810a` touches no F-250 source, test or document row, so the final tree's F-250 material equals what the S48 viewer sprint review read. Unstaged during the pass, not mine and not reviewed: `docs/sprints/CURRENT_SPRINT.md`.
**Author / reviewer**: story authored per the plan and progress records. Reviewer is an independent Claude microscope agent (reviewer B) that wrote none of this material.
**Result**: 0 defects, 2 smells, 0 nitpicks

## Acceptance challenged

- AC1 and AC12, the equality rule and the incomplete refusal, by mutation rather than reading: the clipped and bulk full-value branch disabled, and the plan's own named mutation "compare_json uses `metadata_rows(object)`".
- AC2 to AC4, AC9 to AC11, the browser suite over the real served page and clipboard.
- AC6 and AC8: `compare.rs` and the page's Compare block (`page.html` 11900 to 12300) carry no tier, `Caps`, GPU or WebGL reference. The `tools/bench/subjects.json` and `ci/` changes in `main..HEAD` are F-241, F-249 and F-281 records, none attributable to F-250.
- AC7 and the README and More rows, every sentence read against the code: `VALUE_CAP` 1024 with " [truncated]" (`metadata_rows.rs:34`, `:961`), the copy text is the shown cell text (`copyCompare`, `page.html:12260`), the TSV escaping order (`tsvField`), the incomplete refusals including a prepared video's recorded out-of-order flag (`compare_route`, `serve.rs:2742`), file meta excluded by group (`FILE_META_GROUP`, `compare.rs:35`), Pixel Data not compared, the remote refusal sentence, the creator rules and the trailing pad rule (`text_items_equal`).
- Composition with F-249's landed remote Headers: `openRemoteHeaders` calls `openCompare(null)` (`page.html:11684`), so the Compare section is live in a sheet opened over a remote-owned cell. See S2.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-folder-viewer --test compare` | tree 328e0879 | now | 0, 18 passed |
| `cargo test -p ocelli-folder-viewer --lib compare` | same, includes `compare::tests` and the `compare_route_*` route tests in `serve.rs` | now | 0, 37 passed |
| M1: `rule_equal`'s clipped or bulk branch replaced by `if false` | `compare.rs:345` | now | red, `--test compare` 2 failed (`ac1_rows_match_the_plan_hand_computed`, `ac1_swapped_sides_reverse_the_absent_results`), `--lib` 4 failed (clipped, bulk, later-item clipped, float arm). Reverted |
| M2: A side walked with `ocelli_dicom::metadata_rows(a_parsed.object())` | `compare.rs:121` | now | red, `an_out_of_order_stream_is_refused_as_incomplete` fails. Reverted |
| `node tests/browser/compare.mjs` | release viewer rebuilt from this tree, wasm and core dist built from this tree at 10:11 | now | 0, 34 rows, 6 clipboard writes, swap 2 requests, remote 3 requests |

`git status --short` showed only the unrelated `docs/sprints/CURRENT_SPRINT.md` edit after every revert.

## Defects

None.

## Smells

### S1, `compare_json` carries no no-log contract, which AC10 names

**Where**: `examples/folder-viewer/src/compare.rs:104` to `:116`, the doc comment of `pub fn compare_json`, re-exported by `lib.rs`.
**What**: the plan's Scope says "compare_json's doc contract says the JSON must not be logged" and AC10 says "The compare_json no-log doc contract ... are checked before review". The sentence exists only on the private `compare_route` (`serve.rs:2741`, "The row JSON is the reply and is never logged."). The public function that returns two instances' patient attributes as one string says nothing about logging.
**Trigger and failure mechanism**: any second caller of the public `compare_json`, a CLI or a test helper, reads the function's own contract and finds no restriction, so a diagnostic print of the result is a reasonable local choice that puts patient attributes in a log. This is the hazard AC10 exists to close, and the S48 viewer sprint review already listed it as AC10 partial. It survives on the final tree.
**Expected vs actual**: expected, the `compare_json` doc states that the returned JSON carries metadata values and must not be logged. Actual, no such sentence.
**Smallest fix**: add one sentence to the `compare_json` doc comment, for example "The JSON carries both instances' metadata values, patient attributes included, and must never be logged." No test change is needed. AC10's doc clause is then checkable by reading.

### S2, AC9's owed rerun over F-249's remote Headers sheet has not happened

**Where**: `examples/folder-viewer/tests/browser/compare.mjs:909` to `:960` (the `remote` case) and `page.html:11671` to `:11684` (`openRemoteHeaders` calling `openCompare(null)`).
**What**: the plan's page-slice amendment records that AC9's "F-249 Headers continues to show remote metadata" is shown today as local Headers painting beside a remote frame elsewhere, "and is re-run when F-249's remote Headers half lands". That half is in this tree (`openHeaders` routes a remote-owned active cell to `openRemoteHeaders`). The only AC9 case still opens the sheet with the local viewport 1 active. No browser file opens the sheet over the remote-owned cell and then uses the Compare section, so the composed entry point, where A starts unset and the remote frame is itself a listed choice, is executed by `metadata.mjs` but asserted by nothing. The S48 viewer sprint review named the same gap ("no case where the sheet is opened on a remote-owned cell").
**Expected vs actual**: expected, a case where viewport 2 shows the remote frame and is active, Headers opens, F-249's remote rows paint, the Compare pickers list the local files and "Remote frame in viewport 2", choosing the remote frame refuses with "A remote frame cannot be compared. Compare reads only files this process holds." and sends no `/metadata/compare` request, and two local files chosen in that sheet still compare. Actual, no such case.
**Smallest fix**: extend the `remote` case in `compare.mjs` with `setActive(1)`, `openSheet`, the remote header row count, the option list, the refusal sentence with the unchanged request count, and one local pair compare. Expected values come from the plan's fixed sentences and the existing local fixture rows.

## Nitpicks

None.

## Verified clean

- The equality rule, ordinary versus clipped or bulk, and the parsed-walk binding both go red under mutation, so the AC1 and AC12 fixtures discriminate.
- The route: id-only body, `FileId::parse`, `metadata_reader` with `gone()` and `busy_reply()`, the prepared side's `tags_out_of_order` refusal, `error_reply` for not Part 10, `compare-incomplete` with a fixed sentence, and `retire_request_body` after the reply in the dispatch arm (`serve.rs:637`).
- The page: the token and source-key `live()` check after every await in `fetchCompare`, the one re-ensure of both sides on 410, `compare-unheld` before any fetch, `FileChanged` mapped to `FILE_CHANGED`, the picker never offering one choice on both sides, the copy text captured at the click with a token-checked status, and Copy disabled until a published reply.
- README `:591` to `:616`, More `:179` and `:493` to `:498` are true against the code. The Use book has no F-250 sentence, as the plan's documentation section says.
- No tier, GPU or bench reference reaches the comparison, which keeps the tier A, B and C answer the trivial "full" the plan declares.

## Limitations and handoff

- Only `compare.mjs` of the viewer-browser arm was run, so AC5's full-arm receipt on this tree is not established here, and no verify-ledger entry exists for trees `eb8b7f6c` or `328e0879`.
- The clipboard cases run on headless Chromium on macOS only.
- Next owner: an implementer closes S1 (one doc sentence) and S2 (one browser case), then a fresh independent pass reviews that change.
