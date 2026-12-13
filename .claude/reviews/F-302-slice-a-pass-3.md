# F-302 review, slice A pass 3

**Reviewed**: staged tree `75aabb37d720c9daace0eb6b3d13d75c107ff54a`, HEAD `0df8ccab` plus the staged change set. `git diff 0720d4ab 75aabb37 --stat` shows only `docs/lld/public-api.md`, 6 insertions and 2 deletions, so every other path is byte-identical to pass 2's tree. No unstaged tracked paths. This report is the only file the pass wrote. The probe ran in a detached `git worktree` under the scratchpad with the staged patch applied, and I removed it afterwards. `git write-tree` gave the same hash before and after.
**Scope**: pass 2's D1 remediation. Slice A acceptance evidence carries from passes 1 and 2 because the code is unchanged.
**Author / reviewer**: the author is the Claude implementer agent. The reviewer is an independent Claude Opus 5.5 subagent, the same one that wrote passes 1 and 2. It wrote none of the code or the remediation.
**Result**: 0 defects, 0 smells, 0 new nitpicks

## Pass 2 D1

- **The `VideoDicomwebRequest` row** is gone from the shared-rule table. In its place is a sentence at `public-api.md:158-161`: "`openDicomweb` rejects with `VideoError` code 0 and `loadVideo` rejects with `VideoControlRefused("dicomweb")`", through the video routes' own normalizer. I executed both halves:
  - `video.test.ts` "the new local refusals stay static and never echo request-controlled text" passed. It asserts that `openDicomweb` with an unknown key rejects with a `VideoError` of code 0.
  - I wrote a reviewer probe in the scratch worktree. It used `loadVideo` with `DICOMWEB_LOAD(countedCanvas())` and added `zzUnknown` to the `dicomweb` request. The call returned a promise without throwing. The promise rejected with `VideoControlRefused`, `control` "dicomweb", message "the dicomweb request was refused", not an `OcelliError`. There were 0 canvas transfers and 0 workers.
- **The `:183` paragraph** now says that the three QIDO searches and `loadVideo` reject their promise rather than throw. The same probe called `loadVideo` with a top-level `zzTop` key. It did not throw synchronously, and the promise rejected with `OcelliError` `UnknownOption`, "VideoSourceOptions has no option "zzTop"". There were 0 transfers and 0 workers, so "before any fetch, allocation or write" also holds.
- **"The fifteenth name".** `OPTION_KEY_LISTS` (`options.ts:283-297`) has 15 entries. The table has 14 type rows, and the sentence below it names `VideoDicomwebRequest` as the fifteenth. That matches "these fifteen names" at `:139`.

**Closed.**

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git diff 0720d4ab 75aabb37 --stat` | trees | now | `docs/lld/public-api.md` only |
| `npx vitest run video.test.ts -t "review-probe\|the new local refusals stay static"` | staged patch plus one reviewer probe test, scratch worktree | now | 0, 2 passed, probe lines quoted above |
| Table row count and `OPTION_KEY_LISTS` entry count | `75aabb37` | now | 14 rows plus the sentence, 15 entries |
| `bin/ocelli.sh gate prose` | canonical worktree, read only | now | 0, "voice rules clean over 2390 file(s)" |
| Slice A code, tests, boundary mutations and size | unchanged since `0720d4ab` | passes 1 and 2 | carried |

## Nitpicks still open, not blocking

- Pass 2 N1, pre-existing and outside this diff. `loadVideo` refuses against `VIDEO_LOAD_KEYS` rather than the registered `VIDEO_SOURCE_OPTION_KEYS`.
- Pass 2 N2. `writeStack` does not check `StackFrameKey` records. This is documented and is the lead's decision.

## Limitations

- `gate --floor`, `gate guards`, clippy and fmt were not rerun. Only the LLD changed since pass 2, and the prose gate covers it.
