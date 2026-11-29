F-284 slice B pass 11: 1 defects, 0 smells, 0 nitpicks.

HEAD b141f276, fix round 11, on the lead ruling after slice B review pass 10.
I reviewed `git diff HEAD^ HEAD` against `.claude/reviews/F-284-sliceB-pass-10.md`
and the ruling. page.html was read by grep and bounded ranges only. Probes
ran from `scratchpad/review-284-p11/probe.mjs` and `probeG.mjs` against the
release viewer in headless Chromium, with CDP touches and the Playwright
mouse as real pointers.

## What the round closes

Pass 10 D1 is closed. With a mouse sculpt held, two CDP touches went down on
`#tool-length` and `#rotate`, the mouse lifted, then each touch lifted. The
tool stayed `sculpt`, the rotation stayed 0, and the hold class lifted after
the last touch. Under the class each touch lands on BODY rather than the
button, so the gate and the class both stand between the tap and the control.

Pass 10 D2 is closed. A touch drag across `#scrub` and across `#fps` mid-sculpt
left the frame, the scrubber value and the play rate unchanged. Chrome turned
each drag into a `pointercancel`, which the gate counts as a lift.

The real release paths all work in Chromium:

| Case | Event that released the class | Result |
|------|-------------------------------|--------|
| Refused touch lifted after the sculpt ended | its `pointerup` | lifted |
| Refused touch cancelled (`touchCancel`) | `pointercancel` | lifted |
| Refused touch dragged off the window | `pointercancel`, from the scroll the drag became | lifted |
| Refused mouse press under a touch sculpt, released outside the window | `pointerup` at HTML | lifted |

Every check ran green: vitest, lint, `tsc --build --force`, the core build,
`marks-history.mjs`, `marks.mjs`, `conformance.mjs`, `prose_check.py` and the
duplicate scan.

Each new assertion goes red under a plausible mutation. Each mutation was
applied alone and restored with `git checkout` of page.html:

| Mutation | Result |
|----------|--------|
| M1, click memory only refuses while `sculpt` is held | red, "a refused touch's click ran after the sculpt lifted first" |
| M2, scrubber `input` guard removed | red, "the scrubber's input handler changed the frame while a sculpt was held" |
| M3, `sculptRefused.size > 0` dropped from the class toggle | red, "the hold class lifted while a refused pointer was still down" |
| M4, fps `input` guard removed | red, "the frame rate's input handler did not snap its value back" |
| M5, `pointerup` clears the set without `updateSculptHold` | red, "the hold class stayed on after the sculpt ended and every refused pointer lifted" |

## D1. One missed pointerup leaves the page's controls inert until a reload

page.html:4459 to 4463 and 4477 to 4479. Only two events take a pointer out of
`sculptRefused`. One is that pointer's `pointercancel`. The other is its
`pointerup` while `sculptRefusedUp` still holds it. The next `pointerdown` with
no sculpt held deletes the id from `sculptRefusedUp` only. It leaves
`sculptRefused` alone. So after that press neither its `pointerup` nor anything
later can lift the class. Nothing else clears the set: not a new sculpt and
its end, not `blur`, not `focus`, not `visibilitychange`.

Measured in `probeG.mjs`. A touch sculpt was held. A mouse `pointerdown` was
refused on the toolbar and its `pointerup` never arrived. Then the touch
sculpt ended. After that the class stayed on through all of these:

- two real full mouse clicks on `#tool-length`, which landed on BODY
- a real touch tap
- `blur`, `visibilitychange` and `focus`
- a whole new mouse sculpt and its release

`#tool-length` reported `pointer-events: none` throughout. For as long as
the document lives, the toolbar, both panels, the scrubber and every button,
select and input take no mouse, pen or touch input. That includes the
folder button that would reopen a study. Only the keyboard still reaches
them, and a keyboard Enter on a focused tool button did change the tool.
`sculptHoldGate` does not refuse the pointerId -1 click.

The headless probe cannot drive the real losses, so these are not measured.
Each is one in which the browser is known not to deliver the page a
`pointerup` for a mouse or pen press:

- On macOS, a secondary click outside the sculpting viewport opens Chrome's
  native context menu at mousedown, and the menu takes the mouseup. The page
  prevents `contextmenu` only on `wrap`, at page.html:4656, and the refused
  press is one the gate never lets the page handle.
- The window loses focus with the button held, for example to a system
  dialog, a screen lock or an app switch.
- A pen leaves range on a driver that sends neither `pointerup` nor
  `pointercancel`.

No later event releases the class in any of these. A mouse or pen pointer
keeps its id, so its next press is a reliable signal that the earlier press
is over, but the code discards that signal. A touch gets a fresh id each
time and can only be released by its own `pointerup` or `pointercancel`.
Chromium sent one of the two in every touch case I drove.

Fix. In the no-sculpt `pointerdown` branch, also `sculptRefused.delete(id)` and
call `updateSculptHold()`. A fresh press of the same id proves the refused
press is over, and that press lands on BODY under the class, so nothing
acts. Do the same on a `pointermove` or `pointerover` for an id in
`sculptRefused` whose `buttons` is 0. That releases a lost mouse or pen press
as soon as the pointer moves, before the user even presses again. As the
backstop for a touch whose end never arrives, clear `sculptRefused`, though
not `sculptRefusedUp`, on `blur` and on `visibilitychange` to hidden when no
sculpt is held. The late-click refusal of pass 10 D1 then still holds. Add a
row that refuses a synthetic press with no lift, ends the sculpt, then makes
one real mouse move or press, and asserts the class lifted. It goes red
without the new clear.
