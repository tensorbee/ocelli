S49 intercept pass 1: 0 defects, 0 smells, 1 nitpicks.

Commit a24db7f0 on work/s49-intercept-glm, examples/folder-viewer/tests/browser/window.mjs, corners.mjs and colour.mjs.

## Driven

- Mutation: the body of `armPassthroughRoute` replaced with `return;` in window.mjs only, which removes the pass-through from every window.mjs page and from no other suite (corners and colour were not run under it). Looped window.mjs until it failed: runs 1 to 5 exit 0, run 6 exit 1 with the flake signature, `pendingRegion: exact held request admission timed out for {"path":"/preview","file":"...2","frame":0,...}, saw [...0, ...3]`. The matching ct-1 request never reached the route while its neighbours did, as NOTES.txt describes. Load averages 4.34 to 7.19 over the six runs.
- Restored with `git checkout` of window.mjs (tree clean). window.mjs 15 runs: 15 exit 0, load averages 4.59 to 7.55 (`uptime` before each run is in rev-intercept/fix.log).
- corners.mjs once: exit 0 (load 4.59). colour.mjs once: exit 0 (load 4.63).
- npm run lint 0, npx tsc --build --force 0, prose_check 0. No target/ at the worktree root after any run. No viewer left running.

1 failure in 6 against 0 in 15 is consistent with NOTES.txt (11 in 180 against 0 in 180). It does not prove the fix by itself, but it shows the mutation brings the failure back.

## Checked, no finding

- Coverage. Every `newPage` in the three suites is followed at once by `armPassthroughRoute`, before that page's first `goto`: 27 in window.mjs (26 `page`, plus `page2` in observeHeldLinkTargetThenNewer), 2 in corners.mjs, 2 in colour.mjs. No suite calls `browser.newContext`, `launchPersistentContext`, `window.open` or waits for a popup. The `page.reload()` calls (colour.mjs 363, 433, 478, 497, window.mjs 1025) reuse a page whose interception is already on. observeMultiframe and observeProfileKeys have no hold, but they are covered too.
- Ordering, read in the installed playwright-core 1.62.1 (tools/bench/node_modules/playwright-core/lib/coreBundle.js). `page.route` does `this._routes.unshift(...)` (61324), and `Page._onRoute` (61024) walks the handlers newest first and stops at the first that handles the route. `Route.fallback()` (59325) calls `_reportHandled(false)` with empty overrides, so nothing changes in the request. When no page or context handler handles it, `BrowserContext._onRoute` (61951) ends with `_innerContinue(true)`, which sends url, method, headers and postData only if a fallback set them. None does. Every hold and every hand-written route (abortRoute, refuseRoute, holdTrial, the colour fulfill route) is registered later, so it runs first. These handlers end in `continue`, `abort` or `fulfill`, never `fallback`, so the pass-through never sees a request they took. A held request is held, released and continued exactly as before.
- The race is closed rather than narrowed. On the server side (53327), `setNetworkInterceptionPatterns` adds the request interceptor, and with it `Fetch.enable` (35903), only when there were no matchers before. Once the pass-through is in place, a later route or unroute only replaces the matcher list, and the page never re-enables interception mid-session. Unrouting a hold no longer turns interception off either, so a second hold on the same page does not reopen the window.
- Timing and caching. With interception on, Chromium's HTTP cache is disabled (`Network.setCacheDisabled` follows the interception flag, 35899), and that now holds for the page's whole life rather than only during a hold. This has no effect here because the viewer's one response writer sends `Cache-Control: no-store` on every reply (examples/folder-viewer/src/serve.rs:3579). The viewer registers no service worker. No suite reads resource timing. The request-counting cases (observeMultiframe `posts === 0`, the `/region` and held-tuple `request` listeners) now get their `request` events from intercepted requests. With interception armed before load, every request is paused and reported, so those counts are not weakened. Each request now makes one extra round trip to the Node client, which adds latency to every request. All 15 restored runs and the corners and colour runs passed under that latency.
- Nitpick 1. `HOLD_BUDGET_MS = 8000` is now both `deadline`'s default and the admission timer's value. The terminal deadline still uses the default. No timeout value changed: the diff's only numeric lines move the same 8000 into the constant.
- Nitpick 2. `sawSealed` is set inside `admit`, after the admitting request has been pushed, and the record test checks it first. Nothing is recorded after admission, including the `/inspect` all-hold in observeTiles. Only the admission timeout reads `saw`, and that timeout cannot fire once the hold is admitted, so nothing that reads it loses information.
- Nitpick 3. `alone` starts the viewer inside the `try`. A non-Error throw becomes `name: String(error)`, the original stays as `cause`, and the viewer is stopped by PID only if one started. The mutation run's failure came out as `pendingRegion: ...` with the cause attached.

## Nitpicks

1. window.mjs:750, the comment says the admission deadline starts "with the same 8000 ms value". That repeats the literal the commit just moved into `HOLD_BUDGET_MS`, so it goes stale the first time the constant changes. "with HOLD_BUDGET_MS, deadline's default" says the same thing and cannot drift.

## For the lead, outside this diff

The same latent race exists in other suites, where the first `page.route` runs after the page has loaded: changed.mjs (747, 897) and compare.mjs (444 onward), along with any other suite that adds its first route mid-session. They do not hold an exact request behind an admission deadline the way window.mjs does, so a missed first request would show up there differently or not at all. They were outside this brief. If one of them ever flakes on a missing first request, it needs the same helper.
