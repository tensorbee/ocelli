F-284 slice B pass 10: 2 defects, 0 smells, 0 nitpicks.

HEAD 5f16466f, fix round 10, on the lead ruling after slice B review pass 9.
I reviewed `git diff HEAD^ HEAD` against `.claude/reviews/F-284-sliceB-pass-9.md`
and the ruling. page.html was read by grep and bounded ranges only. Probes
ran from `scratchpad/review-284-p10/probe*.mjs` in a 2 by 1 layout, with a
mouse sculpt held (pointer 1) and CDP touches as the second pointer.

## What the round closes

The gate at page.html:4428 refuses a second pointer's tap when the whole tap
lands while the sculpt is held. A CDP touch tap on each of 70 visible
controls with the sculpt held changed nothing on 69 of them. That covers
every tool, every view button, the layout button, link, Remove, undo, save,
the preset and swatch buttons, both panel toggles, the series entry, the
selects, a selection handle, the other cell and the sculpt's own cell. The
one that changed something was the frame scrubber, which is D2.

In the other direction the gate stays out of the way. A keyboard Enter on a
focused tool button while the sculpt is held is refused, which matches
`onKey`'s hold. A touch tap after the sculpt is released works. A sculpt
whose capture is lost ends through `remoteLostPointerCapture`, and a touch
sculpt cancelled with `touchCancel` ends through `onPointerUp`, so the gate
is never left shut. A mouse cannot share the sculpt's pointerId unless it is
the sculpting mouse.

A pen cannot be tested through CDP. `Input.dispatchMouseEvent` with
`pointerType: "pen"` drives the mouse device, so the pen's press retargets
to the wrap or ends the mouse's capture. Real pen hardware is a separate
device, so nothing here is reported against the pen.

The new rows bite. Each mutation was applied alone and restored with `git
checkout` of page.html:

| Mutation | Result |
|----------|--------|
| M1, both `sculptHoldGate` registrations removed | red, "a second pointer's tap on a tool button changed the tool under the held sculpt" |
| M2, `drag` trimmed from `sculptBegin`'s guard | red, "a second pointer's sculptor press started a sculpt under the held pan drag" |
| M3, `move` trimmed from `sculptBegin`'s guard | red, "a second pointer's sculptor press on the band started a sculpt under the held move" |

S1 is closed.

## D1. A tap that starts under the sculpt runs its click if the sculpt lifts first

page.html:4428 to 4435. The gate looks only at whether a sculpt is held at
the moment each event arrives. A touch's click is dispatched at touchend.
So if the sculpting pointer lifts between the second finger's touchstart
and its touchend, the refused pointerdown's click arrives after
`sculptEnd` and runs.

Measured: with the mouse sculpt held, a touch went down on `#tool-length`,
then the mouse was released, then the touch was released. The event log was
`pointerdown 3 touch (sculpt 1)`, `pointerup 1 mouse`, `lostpointercapture
1`, `pointerup 3 touch`, `click 3 touch`, and the tool changed to length.
The same sequence on `#rotate` turned the view 90 degrees. The same thing
would happen with Remove on the mark just sculpted, or with Synthetic study,
which reloads and drops the marks. A thumb resting on the toolbar during a
sculpt, lifted after the sculpting finger, is enough. This is the "and the
click it would produce" half of the ruling, and the comment at page.html:4424
to 4427 claims it.

The ruling's row cannot see this because its synthetic `click` is dispatched
while the sculpt is still held.

Fix: have the gate remember the pointerIds whose pointerdown it refused, for
example in a `Set`. Refuse that pointer's `pointerup` and `click`, whatever
the sculpt state is by then. Clear the entry at that pointer's click, or at
its next pointerdown or pointercancel. Chrome's `click` is a `PointerEvent`
that carries the tapping pointer's id (the log above shows `click 3 touch`),
so the check needs no guessing. Keep refusing an unmatched click while a
sculpt is held, so the keyboard Enter case stays refused. Add a row for
this: touchstart on a tool button, the sculpt's mouse up, then touchend,
with the tool unchanged. Mutating the gate back to the stateless form must
turn that row red.

## D2. A second finger on the frame scrubber changes the image under the held sculpt, and the sculpt keeps editing the mark it hid

page.html:4571, the scrubber's `input` handler, which the gate cannot reach.
A range input's touch drag is the element's default action. A
`preventDefault` on pointerdown does not cancel it, and neither does a
refused click. With the mouse sculpt held, a touch drag across `#scrub` took
it from frame 0 to frame 7. `showIndex` ran, the selection cleared, and the
active cell's ink showed no marks. The sculpt stayed held. Moving the mouse
on afterwards still pushed the frame 0 ring (its point count went from 34 to
56) while frame 7 was on screen, and the release committed that edit. So the
user ends up editing a mark they cannot see, and the history gets an entry
for a change they never watched. The `#fps` range input moves the same way
(10 to 30), which is harmless to marks but shows the same gap for every
range control.

Fix: either give the scrubber's `input` handler (and any other range input
that changes the view or a mark) its own hold check, which snaps
`scrubber.value` back to the displayed index and returns while `sculpt` is
held, or let the hold own the panels outright. For the second option, put a
body class on in `sculptBegin` and take it off in `sculptEnd`, with
`pointer-events: none` on the toolbar and panels while it is on. Add a row
that touch-drags the scrubber mid-sculpt and asserts that the frame, the
selection and the hidden ring do not change.
