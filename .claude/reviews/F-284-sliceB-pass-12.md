F-284 slice B pass 12: 0 defects, 1 smells, 0 nitpicks.

HEAD 4c1a0c4f, fix round 12, on the lead ruling after slice B review pass 11.
I reviewed `git diff HEAD^ HEAD` against `.claude/reviews/F-284-sliceB-pass-11.md`
and the ruling. page.html was read by grep and bounded ranges only. Probes
ran from `scratchpad/review-284-p12/` (`probeG.mjs` and `probe.mjs` copied
unchanged from pass 11, plus a new `probeH.mjs`) against the release viewer
in headless Chromium, with CDP touches and the Playwright mouse as real
pointers. Every viewer a probe started was stopped by its own PID.

## What the round closes

Pass 11 D1 is closed. probeG replays the pass 11 lock exactly: a touch
sculpt, a refused synthetic mouse `pointerdown` on the toolbar whose
`pointerup` never arrives, then the touch lifts. The hold class is now off
the moment the sculpt ends (G1), the first real mouse click on
`#tool-length` acts (G2), and `#tool-length` reports `pointer-events: auto`
and is the hit target (G7). Under pass 11 the same script left the class on
through every later input.

## Stale memory and a later legitimate mouse click

The mouse keeps pointerId 1, so I drove every way I could find for the
memory to still hold id 1 when the reader clicks after the sculpt ends. In
each case the click was a `page.mouse.down()` and `up()` with no move first,
so no buttons 0 `pointermove` could clear the memory before the press.

| Case | After the sculpt ends | Click acts |
|------|-----------------------|------------|
| H1, refused synthetic down, its up never arrives | class off | yes |
| H2, refused down and up during the sculpt, no click | class off | yes |
| H3, refused down, late refused up after the end, no click | class off | yes |
| H4, real mouse down under the sculpt, held across its end, up on the button | the late up did not act | yes, the next click |
| H5, real full click under the sculpt, consumed | class off | yes |
| H6, refused synthetic touch that never lifts, then a real touch tap | class off | yes |
| H7, as H4, then `blur`, then a click | class off | yes |

The fresh `pointerdown` with no sculpt held clears both layers for id 1, so
no stale entry survives to the click. A keyboard click carries pointerId
-1, which never enters the memory.

## Pass 10 protections

Still hold (probe.mjs). A: two CDP touches down on `#tool-length` and
`#rotate` under a mouse sculpt, the mouse lifts, then the touches lift. The
tool stays `sculpt` and the rotation stays 0, although the class is now off
before the touches lift. B: a touch drag across `#scrub` and `#fps`
mid-sculpt leaves the frame, the scrubber value and the play rate
unchanged. H4 above is the same protection for a mouse: a press under the
sculpt lifted on the tool button after the sculpt ends does not act.

## Checks

All green: vitest, lint, `tsc --build --force`, the core build,
`marks-history.mjs`, `marks.mjs`, `conformance.mjs`, `prose_check.py` and the
duplicate scan.

## Mutations

Each applied alone to page.html, `marks-history.mjs` run, restored with
`git checkout` of page.html only. The tree was clean after.

| Mutation | Result |
|----------|--------|
| M1, the class waits on `sculptRefused.size > 0` again | red, "the hold class stayed on after the sculpt ended, with a refused pointer still down" |
| M2, the fresh press and the buttons 0 move no longer clear the up layer | red, "a click on the length tool did not act after the sculpt ended with a refused mouse press that never lifted" |
| M3, the `blur` and `visibilitychange` clears made no-ops | green, see S1 |
| M4, only the fresh press clear of the up layer removed | green, the row's `page.mouse.click` moves first so the move clause covers it. That clause predates this round and H1 shows the press clear working, so it is noted and not raised |

## S1. The press layer and its blur and visibility backstops do nothing a user or a test can see

page.html:4460, 4472, 4484, 4492, 4502 and 4526 to 4535. Since this round
`updateSculptHold` no longer reads `sculptRefused`. Its only remaining read
is at 4502, OR'd with `sculptRefusedUp`, and every add to `sculptRefused`
at 4477 also adds to `sculptRefusedUp` at 4478, so the OR is decided by
`sculptRefusedUp` alone. The `blur` and `visibilitychange` listeners clear
only `sculptRefused`. So the set and both listeners are write-only state:
M3 deletes the listeners' effect and every suite stays green, and deleting
the set entirely would be equally invisible. The comment at 4444 to 4452
and 4526 to 4529 says the memory forgets a pointer on `blur` and on
`visibilitychange` to hidden. What it forgets there is nothing anyone reads,
and the up and click layer, the one that refuses, survives by design.

No user sees a failure today. The cost is that a reader of the gate takes
the backstop for a real release path, and the ruling's blur clause looks
implemented when it cannot be, because clearing the up layer on blur would
reopen the pass 10 D1 late-click for a touch held across a blur.

Fix: remove `sculptRefused`, its deletes and the two listeners, and say in
the gate's comment that the ruling's blur and visibility clause needs no
code once the class is tied to the held sculpt alone, since the up layer
must survive a blur for the pass 10 D1 refusal. The lead amends the pass 11
ruling's list of forgetting events to match. If the lead prefers to keep
the listeners, the comment should say they are inert defence and no row
covers them.
