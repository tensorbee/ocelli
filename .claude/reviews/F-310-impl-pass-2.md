# F-310 implementation, review pass 2

Reviewer: independent agent, not the author, fresh to the story.

Tree reviewed: staged `27c7193cb54b57ecc4c85ad185571dffd32ad9e3`. Experiments ran
in a private worktree built from that tree, with its own cargo target, both
since removed. The canonical index was not touched, and `git write-tree` there
still prints the same hash.

**Count: 0 defects, 1 smell, 3 nitpicks.**

## What was executed

| Check | Result |
|---|---|
| `cargo test -p ocelli-folder-viewer --lib compare` | 44 pass, including the five `compare_hold_tests` and the two new `serve.rs` tests |
| `cargo clippy -p ocelli-folder-viewer --all-targets -D warnings` | exit 0, warnings only from vendored crates |
| `node --test` on changed, mpeg2-scrubber-case-receipts, chrome-identity, native-video-capability | 109 pass |
| `test_verify_ledger`, `test_sprint_workflow`, `test_guard_readers`, `test_guard_catalogue` | 9, 19, 90, 68, all OK |
| `deviation_check.py` | 38 deviations, OK |
| `prose_check.py`, `sync_agent_skills.py --check` | clean |

Browser, GPU and `gate guards` were not run, as the lead asked.

## Mutations

| Mutation | Result |
|---|---|
| `hold_for_compare` does not renew an existing hold | red, the S1 regression test |
| `compare_route` releases by ids instead of by page and number | red, the header test |
| a forget keeps the id's holds | red, the abandoned-compare test |
| `hold_for_compare` does not prune evicted holds | red, the eviction test |
| a released hold does not pass its frame count on | red, the two-pages test |
| `verify_ledger` skips the host equality check | red, 1 test |
| `_consistent` accepts every `available` record | red, 1 test |

Each mutation was reverted before the next.

## Smell

### S1. The MPEG-2 receipt accepts any refusal on scrub traffic as superseded

- **Where:** `examples/folder-viewer/tests/browser/mpeg2-scrubber-case-receipts.mjs:316`, where `observeNetwork` marks every non-200 answer as `superseded: true`, and `:120-136`, where `verifySuperseded` accepts any status from 400 to 599 with any refusal code on `/video-want`, `/video-source` or `/preview`.
- **Trigger:** a Scrubber run in which the product refuses one intermediate want with 500, or 409 `video-payload`, and then answers the final want and preview correctly. A probe added to the test file in the scratch worktree pushed each of these rows onto a valid witness: a 500 want, a 409 `video-payload` want, a 500 preview, and a 422 `video-demux` source. `verifyMpeg2ScrubberWitness` accepted all four.
- **Expected:** a request is listed as superseded because the page superseded it. Before this amendment the receipt refused any extra post-seed request, because `selected` had to hold exactly one want and one preview. The amendment's purpose was to stop failing on a want the page superseded, which the server answers 409 `video-stale`.
- **Actual:** `selected` now keeps only the consumed entries, and every refusal moves to `superseded`, so a product refusal mid-scrub passes command 04. The receipt also writes `superseded: true` for a request nobody superseded, which is a false claim in the artefact.
- **Contract:** AC19 records superseded traffic. It does not make every refusal acceptable, and the receipt is evidence for the native MPEG-2 path.
- **Smallest regression:** a test in `mpeg2-scrubber-case-receipts.test.mjs` that pushes a 500 `/video-want` row, or a 409 with a code other than the stale code, and expects `verifyMpeg2ScrubberWitness` to throw.
- **Possible fixes:**
  - Accept a non-200 superseded row only with the code a supersede produces, `video-stale`, plus any other code the client really meets on a supersede, named in a closed set.
  - Or require that each superseded want's issue is lower than the selected want's issue.

## Nitpicks

- **N1.** `compare_route` (`serve.rs:3687-3710`) returns its body-shape refusals before `release_compare`, so a compare refused for a malformed body does not settle the page's holds. `docs/lld/dicom-ingest.md:431` says the holds leave when the compare settles "served or refused". The page never sends such a body, and the holds still leave at the next compare, a forget or eviction.
- **N2.** `release_compare` with no page and number (`held.rs:2177`) releases every page's hold on the named ids. A compare without `X-Ocelli-Hold` from one page can therefore release another page's hold on a shared id. Ids are allocated fresh per post, and only `/compare-hold` can place a second page's hold on one, so this does not arise from the shipped page.
- **N3.** The page-side tee keys bodies on path and six headers (`mpeg2-scrubber-case-receipts.mjs:244`) and reads `.at(-1)`. Two 200 previews of the same file and frame with different display headers share a key, so the fallback could read the other one's digest. It is a fallback only for a body CDP lost, and a mismatch makes the receipt fail rather than pass.

## The lead's questions

1. **Hold lifecycle under concurrency.**
   - Two pages: holds are per page and id. One page's settle releases only its own. The second page's hold inherits the frame count, and the two-pages test goes red without that.
   - Abandoned compare: its holds leave at the page's next settled compare, because the release takes every hold numbered at or before the settled one. They also leave at a forget of the id or the page, or once eviction takes the bytes and the next hold prunes them.
   - Late settle: a late settle of compare n releases only holds still numbered n or lower. A hold the live compare renewed carries the higher number and stays.
   - Eviction between hold and compare: the compare answers 410 and the page retries once. That is by design, since the hold is reachable by eviction.
   - Forget during a hold: the hold leaves with the id.
   - Renewal racing a settle: if the renewal lands first, the hold carries the newer number and survives. If the settle lands first and a decode had completed, the bytes are retired and the renewal answers 410. `renewHold` then deletes the stale `filePosts` entry and posts again with the hold.
   - Leak bound: holds are deduplicated per page and id, and pruned when their bytes leave the LRU. Their count is therefore bounded by the posted ids in the cache times the live pages. The bytes they keep stay charged to the same budget.
   - No case was found where a hold the live compare placed or renewed is released before that compare settles, except by eviction or forget.
   - The 400 on a malformed `X-Ocelli-Hold`: no page before this story sent the header, and the pass-1 bare `compare` form was never committed. `parse_header` applies the same once-only, refuse-on-malformed rule it applies to every other `X-Ocelli-*` header. It is safe.
2. **Page-side capture and Linux.**
   - The tee is installed by the harness's init script before page code runs. It copies the bytes the page itself received.
   - The preview digest is still compared with the drawn raster's `rgbSha256`, so the copy does not change what the preview half certifies.
   - The change to what the receipt certifies is S1, which comes from the status-based classification and not from the tee.
   - Linux cannot print native video available. `observe()` on a target other than macOS is a constant `("none", false, None)`, and `decideNativeVideo` refuses a backend on a host that declares none. `--host` has no CLI path. `capability_evidence` now refuses a Linux `available` record, a record that names another host, and a malformed digest. The two ledger mutations above show this.
3. **Host check across machines.**
   - `capability_evidence` runs only in `cmd_record`. It reads `target/viewer-browser/capability-<tree>.json` from the recording machine's own `target`, which the equipped gate on that machine wrote. The ledger is gitignored and per machine.
   - Pre-push and `/release` run `check-commit`, which reads only the commit's trailer. It accepts `native-video@linux` or `native-video@darwin` with no host comparison.
   - So a commit recorded on Linux and pushed from the Mac passes, and so does the reverse. The host equality only refuses a capability file copied from another machine into `target`, which no documented flow does.
4. **Marks readiness.**
   - `startViewports` runs in the same task as the "series." status write.
   - `groupSeries` builds new image objects for every open, so a frame from the earlier open can never be `===` the new `currentImage(vp)`.
   - The `null === null` case cannot hold after `startViewports`, because the series is assigned there.
   - The wait therefore cannot pass on a stale frame.

## Not exercised

- Any browser run, including `compare.mjs`, `marks.mjs` and command 04.
- `gate guards`, `gate viewer-browser` and the Mac half: AC2 and AC10.
