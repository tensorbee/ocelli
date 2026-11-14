# F-249 design independent review, Codex pass 1

Reviewed plan: `/private/tmp/ocelli-s48-design/.claude/plans/F-249-design.md`.
SHA-256: `6e6dc4f363b6a90e02d4fed6e2af7b11f2457f2b17a82836066ef0e42f27f83e`.
Source base: `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Review date: 2026-11-14. Verdict: revisions required. Counts: 4 defects, 0 smells, 1 nitpick.

## Defects

1. **D1, the floating pixel retention repair has no usable carrier.** Scope lines 786 to 789 promise emptying and recording Float Pixel Data and Double Float Pixel Data. The concrete APIs at 855 to 875 accept one untagged `Option<usize>` which overrides only `(7FE0,0010)`. Ownership at 1101 budgets one usize. AC16 and AC17 cover native and encapsulated ordinary Pixel Data, with no floating fixture. Existing `dataset_text` at `examples/folder-viewer/src/preview.rs:4328` special-cases only ordinary Pixel Data. Its floating values use the bulk threshold, so a small floating value also has different existing text semantics. Minimum fix: define recorded length by actual pixel tag, including an explicit local and remote floating row rule, update all helper signatures and F-250 contract consumers, and assert local versus emptied remote equality for OF and OD fixtures on both sides of the bulk threshold. Do not silently apply the ordinary Pixel Data length to another tag.

2. **D2, AC9's live record does not yet prove a walk-time reparse is observed.** Lines 599 to 604, 959 to 964 and AC9 assume incrementing the parse helper also changes the record read after `metadata`. F-202 Scope says `decode_staged` writes the 76-byte record per decode at lines 1171 and 1214 to 1218. It names its separate record buffer at 1137. It does not explicitly require the parse helper to rewrite that buffer on every increment. A valid implementation can maintain its counter separately and serialize it during decode. A mistaken metadata reparse then leaves the last record at 1. The stage-only test now correctly names the helper counter, but the browser's second-open assertion still depends on this unspecified write. Minimum fix: require `metadata` to refresh the record's counter from the helper-owned count after the walk, or specify a directly observed counter API. Name a mutation which reparses in metadata without calling decode and require its reported count to change. No additional parse is needed to expose the count.

3. **D3, the repaired trap AC conflicts with the concrete page route.** AC10 correctly requires page-owned trap refusal and no post after a trap. Lines 971 to 977 still specify posting whenever `remoteDisplayed` is true, and Approach step 6 still sends trap handling to the worker. The state table contains only pending-request trap handling, with no already-trapped open. F-202's `remoteDisplayed` survives until `remoteRelease`, so that predicate alone cannot implement AC10. Minimum fix: put the page trap-state guard before posting in the concrete `openHeaders` algorithm, add the already-trapped transition, and label the worker refusal as defensive only. Preserve the existing pending-request trap resolution and retry AC.

4. **D4, the current open question reopens an already authorized operator choice.** The operator decision at 254 authorizes the explicit decode accept rebaseline. Open question 1 at 1575 still sits under Needing the operator, offers approve versus defer, and says owner at approval. This leaves an implementer with conflicting authority. Minimum fix: move the question to the resolved list with the authorized bounded decision, retaining both measured retention branches, exact accept path, unchanged render record and unchanged tolerance. Measurement remains implementation work, not a new permission request.

## Nitpick

1. **N1, the deferral list remains incomplete.** The missing-evidence list at 1404 correctly includes AC17. Open question 1 at 1591 still lists AC9 to AC11, AC16 and AC18 only. If retained as a historical consequence, include AC17's remote half and distinguish AC14's budget evidence. This is the recovered round-4 N3 repair.

## Brief repair audit

D1's even-length AC3 cases, including 1025 plus a pad, 1024 plus two pads and 64 versus 66 bytes, landed. D2's full ordinary Pixel Data row and VM mutation landed. D3's AC10 landed but its concrete route is incomplete as D3 above records. D4's byte-counting pass, exact-capacity second pass, release to allocator and retained linear memory wording landed.

S1 names all banned whole-value conversions and permitted per-item operations. S2 separates the no-finding conformance test from three direct VM helper tests. S3 names both conformance write paths. S4 adds reserved-group and low-block creator fixtures. S5 corrects the stage-only observation, with D2 above remaining for the browser record. S6 adds the implicit decoder retention route and measured-at-accept cost. S7 keys creator declarations by their own value. S8 distinguishes pad-only VM1 from present-empty VM0 and makes F-250 compare VM. S9 is stated but incomplete as D1 above records.

N1's three exports, N2's ordered private-group rules, N4's temporal variants and preserved parsing limitation, and N5's independent F-250 painter all landed. N3 is still incomplete as recorded above.

## Bounded verification and arithmetic

Read the full plan, recovered round-4 brief and relevant F-202 contract. Checked existing local headers formatter, pixel_note and primitive lengths at `examples/folder-viewer/src/preview.rs:4318` to `:4418`, conformance skip and value_count at `crates/ocelli-dicom/src/conformance.rs:835` to `:849` and `:909` to `:929`, and F-202's record lifecycle. The source does skip blank primitives before VM checking. The binary VM helper unit cases would distinguish zero from nonzero data where that existing conformance test cannot.

The stated bound recomputes: path 2187, value 6156, creator 384, name 63, structure 128 sum to 8918. `4097 * 8918 + 4096 + 2 = 36,541,144`. The counted row cap cases also sum correctly. The PN byte listings contain 16 and 14 bytes and include legal padding. These are static derivations, not runtime allocation proof. Existing dictionary measurements and external library citations are historical evidence, not measurements rerun by this review.

No product implementation, browser, wasm, budget accept or gate was run. No patient data was opened. The restricted F-273 plan was not opened. Source behavior introduced by these drafts remains to be implemented and tested.

## Unresolved decisions

No new operator decision is needed for the recorded decode rebaseline. The actionable items above are concrete design repairs and evidence requirements. Current approval remains blocked by D1 to D4.
