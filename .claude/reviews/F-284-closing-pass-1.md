F-284 closing pass 1: 0 defects, 0 smells, 3 nitpicks.

Reviewed tree: work/f-284-c-glm-s49 at 0080611e. Scope: 550e2dcf, the F-284 side of merge 9ef37554 (read through `git show --remerge-diff`), dba18d74, dd1f9a1a, and the completion fix commits fbdcac83 and 0080611e. Those last two were read as `git diff 5c569faf HEAD`, the branch's merge base with sprint/s49. sprint/s49 has moved on since then, so a plain `git diff sprint/s49 HEAD` would also show F-252 and F-283 work running backwards. The two audit report files were left out.

Commands, all exit 0: `npx vitest run` (85 files, 2009 tests), `npm run lint`, `npx tsc --build --force`, `npm run build --workspace packages/core`, `marks-history.mjs` alone (every row and the closing line), `marks-tools.mjs` alone, `python3 scripts/prose_check.py`, `bin/ocelli.sh gate docs` (ALL GREEN), and the duplicate scan of page.html (1 inline script, no duplicate top-level declaration). Each viewer started was stopped by its own PID through the suite's `stopByPid`. No `target/` exists at the worktree root.

## What was checked

- 550e2dcf. `observeRemote` now passes `server.child` to `stopViewer`, the same shape every other suite uses. The gate comment's new wording matches the pass 13 behaviour ("forgets a pointer at the click that follows its lift").
- 9ef37554. README keeps the sprint's Rotate planar and Magnify lens and takes F-284's "Eraser, Sculptor and Text, whose eight new controls" (six plus two). bin/ocelli.sh line 70 names marks-history.mjs, mpr.mjs, F-284 and F-203, and lines 374 to 375 run both marks suites. The public-api F-ID line carries F-284 and F-202. page.html keeps `syncHistoryButtons()` ahead of the F-203 block, which it does not reference. dicomweb.mjs keeps both `closeAllConnections` and the socket destroy. The more.html row's contradictory tail was closed in fbdcac83.
- dba18d74. Both page-volume harnesses stub `sculpt: null`. The F-203 vitest rows pass.
- dd1f9a1a and 0080611e. `etdrsLaterality(vp)` still serves placement (page.html:10545) with unchanged behaviour, so F-283's readout rows in marks-tools.mjs stay green. The rebuild reads `etdrsImageLaterality(imageForKey(key))`. Every image from the open carries `info` (page.html:1936, 1950), so the record's own image always answers. The rebuild's `laterality === "L"` flag matches placement. `etdrsMarks` accepts that flag and does not use it (packages/core/src/marks.ts:252), as the new comment says.
- API samples. In use.html:988-1011 and more.html:637-661, every call matches `packages/core/src/annotation-state.ts` exactly: `putAnnotations(state, puts, removedIds)`, `refreshAnnotations(state, puts)`, `removeAnnotation(state, id)` and `ANNOTATION_HISTORY_CAP`. Each sample would run. "m1" is put before the batch removes it, `editedA` replaces a record the batch put (refresh refuses an absent id), and `recordB.id` is removed after its put. The use.html:886 sentence matches `markNearGeometry`, `sculptExternal` and `sculptPush` in `sculpt.ts:358`, `:954` and `:1007`. The public-api signature block matches the source exactly.
- LLD. The record builder paragraph (public-api.md:349-385) was read against `mark-documents.mjs:706-1002`, covering the refusals, the drawn-order paths, no `mark.result`, the IMAGE child omission, the whole-record refusal, `markToRecord` and `changedGroups`. The feature-availability paragraph's "returns a new annotation state per call" is true.

## New browser rows, mutation results

Each mutation was applied to `examples/folder-viewer/src/page.html` only. The suite's `ensureViewerBinary("release", true)` rebuilt the release viewer, and the named rows ran through a scoped driver that imports the suite's exported `observe*` functions. The file was then restored with `git checkout` of that file. Unmutated, the same driver ran both rows green, and that run also left the viewer binary rebuilt from the restored page.

| Mutation | Row | Result |
|----------|-----|--------|
| `noteFromGroup` reads `etdrsImageLaterality(displayedImage(activeViewport()))` (page.html:11844), audit 2's M1b | observeEtdrsRebuildSide | Red: "the rebuilt grid's side read "R", not L, with the R image displayed". observeEtdrsLaterality stays green under the same mutation, as audit 2 found, so the new row is the one that pins it |
| `applyHistory` clears `keyImages` (page.html:11998), audit 2's M6b | observeLoadEntry | Red at the stated assertion: "the load's undo reverted the key-image list: 0". Audit 2's N3 is closed |

## Nitpicks

N1. `examples/folder-viewer/tests/browser/marks-history.mjs:3705`. `problemsOf` checks that every other row ran through its seen-line prefix. The new row's line, "etdrs rebuild read the record's own image...", matches no check, and the nearby "etdrs rebuild kept" prefix belongs to observeEtdrsLaterality. So if a later edit drops the `observeEtdrsRebuildSide` call at `:3752`, the suite stays green and loses the only row that pins the record's own image. Fix: add `if (!seen.some((line) => line.startsWith("etdrs rebuild read"))) problems.push("the etdrs rebuild side row did not run");`.

N2. `docs/lld/feature-availability.md:233-234`. "the same refusal the other F-263 controls declare" still leans on a refusal that the F-263 paragraph at `:211-225` never states. This is the second half of audit 2's N2, and round 2 left it in place. Fix: say it plainly, for example "the same named sentence the region window and the ETDRS grid give without that build", or add the dist refusal to the F-263 paragraph.

N3. `docs/lld/public-api.md:369` and `examples/folder-viewer/src/mark-documents.mjs:812`. These call the record root "PS3.16 TID 1410 row 1's root". TID 1410 row 1 is the Measurement Group CONTAINER itself, which is each per-mark group. The root that holds those groups is a page-internal container with no TID 1410 row of its own. It is never written to a file, because the save path goes through `markToGroup` and `buildDocuments`, so no user can see it. Fix: say "a CONTAINER root, internal to the page, whose CONTAINS children are the TID 1410 groups".
