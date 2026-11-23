# F-263 phase 1, independent review, pass 5 (slice 14, the toolbar cap)

Reviewer: Claude (Fable 5.1), read only. Tree `63afa546` over the sprint
composition `5dfb59f6`, one file, six CSS lines in `.toolbar` (page.html
202 to 207). Geometry below is hand computed from the page's own CSS, the
toolbar markup in both trees and the window sizes read from every browser
suite blob in the composition.

## The mechanism, checked

`body` is `grid-template-rows: 44px auto minmax(0, 1fr) 40px 28px auto`
(38). Row 1 is the 44 px topbar, row 2 the toolbar (`grid-row: 2`, `flex-wrap:
wrap`, `gap: 2px`, `padding: 6px`, no height cap before this slice), row 3
`#wrap` at `minmax(0, 1fr)`, row 4 the 40 px scrubber, row 5 the 28 px
sentence, row 6 `#prefs-note` at `auto`, 12 px type at 1.4 plus 2 and 4 px
padding and a 1 px border, 23.8 px. Side columns are `--left` 232 and
`--right` 264, or 196 and 236 under 1440 px (735). Buttons are `.icon`, 32 by
32, `flex: none`, separators 1 px with 6 px margins. GLM's mechanism is
right: an `auto` row has no cap, so once the wrapped toolbar exceeds
`100vh - 136px` the `minmax(0, 1fr)` row goes to zero.

The numbers hold. At 532 by 800 column 2 is 100 px, the inner width 88, two
buttons per row. The composition's 39 buttons and 5 separators wrap to 20
rows, 20 * 32 + 19 * 2 + 12 = 690 px (measured 688), and the view row is
800 - 136 - 690 < 0. The pre-phase-1 toolbar of 33 buttons wraps to 17 rows,
588 px, leaving 76 px, so the canvas still followed the window. With the
cap at 600 the view row keeps 800 - 136 - 600 = 64 px.

## The reserve and the passing sizes

200 is not a constant the page has. The derivable part is the other rows,
44 + 40 + 28 + 24 = 136, and the remaining 64 is a chosen view minimum,
defensible but unreadable as a bare 200. See S1.

The cap engages only where the toolbar exceeds `100vh - 200px`. The suites'
windows are 1600 by 1000, 1440 by 1000, 1400 by 900, 1200 by 800, 1180 by
860, 1100 by 900, 1100 by 800, 960 by 700, and the waveform suites' derived
1032 by 800 and 1032 by 698 (their 600 by 450 is the device canvas, not the
window). Caps there run 498 to 800 px while the toolbar is two or three rows,
78 or 112 px, so the layout is unchanged. Only decimation's 532 by 800
engages it. video.mjs's 64 by 64 page drives the calc negative and
`min-height: 44px` governs, unchanged in effect. One handoff correction: at
1100 by 800 column 2 is 668 px and 39 buttons with 5 separators need 1399 px,
so the toolbar is three rows (112 px), not "one row, about 45px", two rows
(78 px) before phase 1. The 34 px the view loses there is absorbed because
the waveform suites size the window from the measured canvas. See N1.

## Reach

A scrolled toolbar hides nothing from the keyboard, `onKey` dispatches by
`data-key` without reading layout, nor from the suites, whose `locator.click`
and `page.click` scroll the target into view inside a scrollable ancestor,
and no suite clicks a toolbar button where the cap engages. `overflow:
hidden auto` is the `#series` and `#inspector` idiom (140, 468).

## Regression or exposure

Both. The suite's measured behaviour regressed on the composition, and the
collapse is a latent fault of the base layout: the 33-button toolbar already
collapses at any window where its wrapped height exceeds `100vh - 136px`,
for example 532 by 700 (588 px toolbar) or any width under 500, where one
button fits per row and the toolbar is 1132 px tall. No suite visited such a
window, so F-263's six buttons exposed it at the one narrow window
decimation does visit. The cap fixes the class, not only the instance.

## Findings

- S1. `max-height: calc(100vh - 200px)` should be written as its derivation,
  `calc(100vh - 44px - 40px - 28px - 24px - 64px)` with the comment naming
  the four rows and the 64 px view minimum, so the next row added to the
  grid moves the cap with it instead of silently eating the reserve.
- N1. The handoff's "one row, about 45px" at 1100 by 800 is wrong, the
  toolbar is three rows there. The claim matters to nothing in the fix.
- N2. `overflow: hidden` clips the 2 px `:focus-visible` outline on the
  first and last button of a row, the same cosmetic clip `#series` has.

The fix is correct, minimal, and the right shape. `63afa546` is the tree to
compose.

0D/1S/2N
