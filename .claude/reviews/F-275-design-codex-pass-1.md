# F-275 design review, pass 1

**Reviewed**: coordinator-repaired draft, SHA-256
`c61b4364f7e3206eebe73de8735035ff709944b42abc43b6933f8c104cc6df19`.
**Author / reviewer**: GLM drafted the plan, the Codex coordinator recorded
the keep decision, and a separate Codex agent reviewed it independently.
**Result**: 1 defect, 0 smells, 0 nitpicks.

## Acceptance challenged

Challenged AC4 at the commit boundary between `askSeriesWindow`'s return and
`ensureSeriesWindow`'s `.then`, rather than only while the response is held.
Inspected the actual Promise chain, change marker and map owners. Recomputed
all three named pools with the existing synthetic fixture functions.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Read askSeriesWindow, ensureSeriesWindow, heldId, markChanged and cache invalidation | Current design-worktree page source | Now | Read. The reply check and map commit are in separate Promise continuations |
| Node microtask interleaving probe below | Proposed guard and actual consuming chain shape | Now | 0, changed true and stale entry committed true |
| Node import of seriesSample, storedAt and ptSlope, no browser launched | Canonical checkout's existing `auto.mjs`, literal A/B/C cases | Now | 0. A: 7056 values, centre 128.5, width 233. B: 6615, 128.5, 233. C: 7056, 270, 516 |

No browser, source mutation or verification profile ran.

## Defects

### D1, refusal can occur after the proposed guard but before the map commit

**Where**: Approach item 1, the check before `askSeriesWindow` returns, and
the unchanged `ensureSeriesWindow(...).then` containing `seriesWindows.set`.

The guard checks changed files after JSON parsing, then returns the entry
from an async function. The actual map write runs in the consuming `.then`.
A pending file-probe continuation can run between those two microtasks. It
marks the file changed, but does not change cacheGeneration or the series
maps. The consuming job then installs the pre-change entry, violating the
selected in-flight discard rule.

This independent Node probe exited zero and printed both fields true:

```js
let releaseJson;
const body = new Promise(resolve => { releaseJson = resolve; });
let changed = false;
let committed = false;
async function ask() {
  const reply = await body;
  if (changed) return null;
  return { center: reply.center, width: reply.width };
}
const job = ask().then(entry => { if (entry) committed = true; });
releaseJson({ center: '128.5', width: '233' });
Promise.resolve().then(() => { changed = true; });
await job;
console.log({ changed, committed });
```

This is a reproduction of the prescribed async algorithm, not an executed
browser defect in a repair that has not been implemented.

**Repair**: validate the request's source-change identity at the actual map
commit, in the same synchronous continuation as `seriesWindows.set`. A
failure must take the bounded re-ask path without the refused file. Preserve
the keep rule for an entry already committed before the change. Add a
control that schedules `markChanged` after the response guard and before
the consuming job, then asserts no stale set and exactly the required
re-ask. Retain the existing held-request and held-response cases.

## Smells

None recorded.

## Nitpicks

None recorded.

## Verified clean

The operator selects keep for an already pooled entry and discard for an
in-flight answer based on refused bytes. These are distinct states. The
plan preserves per-open invalidation, idempotent changed membership and
the existing no-arithmetic centre/width text. Its request-versus-response
holds discriminate different orderings and the appended release-order
amendment waits for the actual changed membership before release. A and B
are numerically equal, so skipped fields and request count are correctly
used as their discriminators. The rewritten folder's pool C differs and
makes reopen observable. The tile-mode exit correction is explicit.

## Limitations and handoff

This bounded pass establishes the arithmetic and feasible microtask order,
not browser acceptance. The new timing control must run through the actual
page and job owner. F-280's later ownership refactor must preserve both
states and rerun these controls. No new operator choice is needed.

No patient data or F-273 plan was opened. No plan/product edit, staging or
commit was performed by this reviewer.
