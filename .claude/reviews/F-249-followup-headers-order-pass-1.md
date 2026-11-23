# F-249 follow-up, Headers out-of-order notice after video prepare, review pass 1

Independent adversarial review of the staged GLM change in
`/private/tmp/ocelli-s48-glm-followups` (HEAD c2417021, base tree 11404840,
staged index tree 4492d858). Nothing was fixed, staged, committed or reset.

## Commands

All with `CARGO_TARGET_DIR=/private/tmp/ocelli-s48-glm-followups/target`.

| Command | Exit | Result |
|---|---|---|
| `cargo test -p ocelli-dicom` | 0 | 492 passed, 0 failed, incl. `the_recorded_order_flag_joins_the_parse_flag` |
| `cargo test -p ocelli-folder-viewer` | 0 | 570 passed, 0 failed, incl. both new `headers_route_*` tests |
| `cargo clippy -p ocelli-dicom -p ocelli-folder-viewer --all-targets -- -D warnings` | 0 | no warnings |
| added-line scan for em-dash and `; ` | 1 (no match) | clean |

After the mutations every touched file was restored from a saved copy and
confirmed with `cmp`, and `git diff --stat` (index against worktree) is empty.

## Mutations

Each mutation ran `cargo test -p ocelli-dicom -p ocelli-folder-viewer --no-fail-fast`.

| # | Mutation | Exit | Red tests | Verdict |
|---|---|---|---|---|
| M1 | `metadata_rows.rs`: `parsed.tags_out_of_order() \|\| recorded` becomes `recorded` alone | 101 | `the_recorded_order_flag_joins_the_parse_flag`, `headers_route_keeps_an_out_of_order_video_notice_after_prepare` | killed |
| M2 | `preview.rs`: `headers_json` delegates with `true` | 101 | `conformance_by_id_matches_the_body_form` only | killed, but only incidentally |
| M3 | `serve.rs:2726`: the body branch calls `headers_json_with_recorded_order(&request.body, true)` | 0 | none | **survives** |
| M4 | `metadata_rows.rs`: `\|\|` becomes `&&` | 101 | same two as M1 | killed |
| M5 | `held.rs`: `MetadataReader::Posted` answers `true` | 101 | `headers_route_adds_no_notice_to_an_ordered_video`, two compare-route tests, `conformance_by_id_matches_the_body_form` | killed |
| M6 | `metadata_rows.rs`: `\|\|` becomes `!=` (XOR) | 0 | none | **survives** |

The coordinator's mutation, passing `false` at `serve.rs:2720`, was not
repeated. M1 and M4 cover the same seam from the other side.

## Findings

### Defects

None.

### Smells

**S1. The both-flags-true case of the new public function is untested, so XOR survives (M6).**
`crates/ocelli-dicom/tests/metadata_rows.rs:3088`. The test calls the
function on (ascending, true), (ascending, false) and (shuffled, false). It
never calls (shuffled, true). The doc comment at
`crates/ocelli-dicom/src/metadata_rows.rs:272` says the flag joins the
parse's own, which is an OR, but `parsed.tags_out_of_order() != recorded`
passes every test in both packages. Failure scenario: a caller holds bytes
that are themselves out of order and also passes a recorded true, for
example a later prepare path that keeps a partly reordered Part 10, or a
refactor that "toggles" the flag. The notice disappears with every test
green, which is exactly the defect this follow-up exists to close. One
assertion that `with_recorded_order(&shuffled, true)` still holds the notice
row kills M6.

**S2. The `/headers` body branch has no route-level guard against a spurious notice (M3).**
`examples/folder-viewer/src/serve.rs:2726`. No test posts an ascending body
to `/headers` and asserts the notice row is absent, so the body branch can
be given `true` with everything green. M2, the same bug inside
`headers_json`, is caught only by `conformance_by_id_matches_the_body_form`
(`examples/folder-viewer/tests/preview.rs:8526`), a conformance test that
compares the id reply to `headers_json` and would go blind if both sides
moved together. Before this change the body and id branches shared one
call. Now they are two calls with two flags, so the split is new surface.
Failure scenario: a later edit passes the reader flag, or `true`, to the
body branch and every ordered local file shows "elements are out of tag
order" in its Headers sheet. The ordered-video test covers only the id
branch, before and after prepare.

**S3. No LLD sentence records that `/headers` keeps the notice after a video is prepared.**
`docs/lld/dicom-ingest.md:303` to `313` documents that
`/metadata/compare` reads a prepared video through its metadata and that
`compare-incomplete` covers "an out-of-order stream, including after a
video is prepared". Nothing documents the `/headers` counterpart this
change fixes, and `dicom-ingest.md` does not describe the `/headers`
notice at all. The behaviour is now asymmetric between the two documents
and the code, and a reader of the LLD cannot tell the defect was fixed.

### Nits

**N1. The serve tests match a substring, not the notice row.**
`examples/folder-viewer/src/serve.rs:11599` and `11638` check
`contains("out of tag order")`. That phrase appears only in the notice
row's value today (`metadata_rows.rs:505`), so the check is sound in
practice. It does not assert `"kind":"notice"`, that there is exactly one,
or its position between file meta and the data set. The ocelli-dicom test
checks the full sentence plus a `"kind":"notice"` substring separately,
which also does not tie the two to one row. A duplicated notice would pass
both.

**N2. A library doc comment names an example binary's internal.**
`crates/ocelli-dicom/src/metadata_rows.rs:276` says "which the held
metadata reader's `tags_out_of_order` reports". The held metadata reader is
`examples/folder-viewer/src/held.rs:351`, `pub(crate)` in an example. The
library should say what the flag means, the original stream's order as a
preparation recorded it, not where one consumer keeps it.

**N3. The after-prepare test prepares twice.**
`serve.rs:11591`. `prepare(&f)` posts `/video-source`, then
`f.viewer.prepare_video_source` is called again to hold a lease. It does
really prepare: `file_bytes(f.file).is_none()` is asserted and the second
reply goes through `MetadataReader::Prepared`. The second call is only a
lease holder. A comment saying so would stop a reader assuming the route
call alone is under test.

### Checks the brief asked for

- **Does the after-prepare test prepare?** Yes. It goes through the
  `/video-source` route, asserts the original bytes are retired, and the
  second `/headers` reply reads the rewritten metadata Part 10. It asserts
  the notice before prepare too, which proves the fixture is flagged
  without trusting the comment.
- **Does the ordered-video test cover both sides?** Yes, before and after
  prepare, both by file id. It kills M5. It does not cover the body branch
  (S2).
- **`/inspect` has no out-of-order notice.** Confirmed.
  `examples/folder-viewer/src/preview.rs:3540` `inspect_json` parses and
  builds `InspectParts` and never reads `tags_out_of_order`, and
  `serve.rs:2628` passes no flag. There is nothing to lose there.
- **Other routes reading a prepared source.** `serve.rs` reads metadata
  through `metadata_reader` at 2628 (`/inspect`), 2717 (`/headers`) and
  2761 and 2766 (`/metadata/compare`, which already honours the flag at
  2785), and through `charged_metadata_reader` at 1086 (waveform prepare,
  no rows). No other route serves metadata rows. Outside scope:
  `/conformance` goes through `held_or_body_json` and `file_bytes`
  (`serve.rs:2796` to `2815`), so a prepared video answers 410 and the page
  retries with the original File as the body, as
  `dicom-ingest.md:293` documents. It loses nothing, but it is the one
  metadata route that does not read through the metadata reader.
- **API inventory.** There is no Rust public-API inventory or test for
  `ocelli-dicom`. `docs/lld/public-api.md` is the TS shell surface. The new
  function is re-exported in `crates/ocelli-dicom/src/lib.rs:75` and
  imported by the crate's integration test, which is all the tree requires.

## docs/lld/dicomweb.md

The change replaces the F-245 "remote image display is not available yet"
sentence at line 206 and adds the F-249 page-half paragraph at lines 241 to
272. Checked against the plan amendments "after the page remote slice
review pass 1" and "pass 2" in `.claude/plans/F-249-design.md` (2459 to
2531) and against the worktree's `page.html`.

### Stale or missing after the pass 2 rulings

1. **Line 258 to 260**, "`remoteHeadersSettle()` runs at the top of
   `remoteRelease`. A pending request shows D6 at once and a late reply is
   dropped." Pass 2 N1 extends release to painted rows: when the sheet
   already shows remote rows, release replaces them with the D6 sentence
   and the Checks text and badge return to the local cell's. The paragraph
   covers only a pending request and is missing that rule.
2. **Line 260 to 263**, "A trap on the owner's pair runs `remoteRelease`, so
   the cell becomes local and Headers then paints its local rows". True for
   a sheet opened after the trap, but with N1 a sheet open at the trap shows
   D6 first. As written it reads as if the open sheet repaints local rows.
3. **Missing, pass 2 N2.** A canvas fault, `remoteCanvasFault`, takes the
   release path a trap takes, so a pending sheet request settles with D6 and
   never reads "0 rows" with no sentence. The paragraph names only traps
   and `remoteRelease`. In the worktree `page.html:3261` `remoteCanvasFault`
   still tears the pair down itself and does not call
   `remoteHeadersSettle`, so the ruling is not yet in code either.
4. **Missing, pass 2 N3.** `remoteDisplay` refuses while an owner exists,
   so one pair serving one remote cell no longer rests on the disabled
   button alone. The paragraph says nothing about it.
5. **Line 267 to 268**, "`paintRemoteChecks` writes ... and `syncChecksBadge`
   hides the Checks badge while the active cell is remote". Still true, but
   incomplete after N1, which says the Checks text and badge are restored to
   the local cell's on release.

Pass 2 S1 (the in-flight assertion after the retry) is test evidence and
needs no LLD sentence.

### Claims the plan does not support, or overstates

6. **Line 269 to 270**, "so patient values appear in no console line, page
   error or status line". Not logging rows and not using `innerHTML` do not
   by themselves imply that no page error carries a value. The plan states
   the evidence as an observation of console output and page errors on the
   remote path (plan line 231), not as a consequence of those two rules.
   Write it as the observed property, or drop the "so".
7. **Line 270 to 272**, "The remote sheet paints the same rows with WebGPU
   and WebGL2 taken away from the page, because the render worker draws on
   the CPU on every tier". The sheet's rows come from the decode worker and
   are painted as DOM text, so the render worker's CPU drawing is not why
   they survive GPU removal. Pass 1 N3 uses the CPU-render fact to explain
   why no tier resolves on the remote route, a different point. It also
   omits half of AC12's evidence, the source check over the sheet functions
   on both halves.
8. **Line 249 to 252**, the reply checks. The paragraph lists `generation`,
   `decodeGeneration` and the triple as "the last three", but
   `remoteHeadersReply` (`page.html:11657`) also requires the sheet token to
   equal `headerToken` and `owner.vp.remoteDisplayed` to hold before it
   paints. The order "checks the reply in order" is then not the order the
   code checks. Minor, but the sentence claims completeness.
9. **Line 206**, "F-202's Display then shows the fetched instance in the
   active cell through the browser workers." Supported by pass 2's last
   bullet. "then" directly after "A new intent or a cancel releases the
   staged body only" reads as if Display follows a cancel. Display consumes
   the staged body with `takeStagedInstance` (`page.html:2625`), which is
   what the sentence should say it follows. Pass 2 also says F-202 is
   Partial, and an unconditional present-tense sentence in the F-245
   paragraph does not carry that.

### Historical narration that does not belong in an LLD

10. **Line 264 to 266**, "The page keeps no trap flag, because
    `remoteStillOwner` already refuses a dead pair and a guard no behaviour
    reaches is dead code held only by a text check, and
    `remoteHeadersTrapped` and its source check are removed." "are removed"
    narrates a change to an earlier slice, and naming a function that no
    longer exists describes the past. The rationale about dead code is
    plan reasoning. The LLD should state what holds: a dead pair fails
    `remoteStillOwner` and the sheet shows D6 without posting.
11. **Line 206**, the replacement sentence is fine as text, but the removed
    "no decode or render runs on this path" was still true of the F-245
    fetch path itself. Nothing now says the fetch and validate path decodes
    nothing, which the earlier paragraph relied on.

## Verdict

**Not clean.** No defect in the code change: the fix is correct, scoped to
the id branch, and both new serve tests and the ocelli-dicom test go red
under the mutations that matter most (M1, M4, M5). Three smells remain. S1
and S2 are each a surviving mutation, the first on the new public
function's contract and the second on the body branch the change split off.
S3 is a missing LLD sentence for the behaviour fixed. The
`docs/lld/dicomweb.md` paragraph is stale against all three pass 2 rulings
and the N1 Checks restore, carries two unsupported causal claims, and
contains historical narration.
