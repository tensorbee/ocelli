# F-247 local half, independent review pass 3

Tree c05b42b6 over pass 2's tree 2f4b0083. Read-only, git plumbing only.

## (1) Scope

`git diff --stat` names exactly three files:
`crates/ocelli-pixel/src/mask.rs` (11 lines), `docs/lld/public-api.md`
(5 lines) and `examples/folder-viewer/src/page.html` (5 lines). Nothing
else moved.

## (2) N1, display_value now derives from hit

`hit` is byte-identical across the two trees. `display_value` is now
`self.hit(pixel).and_then(...)` mapping `Shutter` to `self.shutter_display`
and `Overlay` to `Some(self.overlay_display)`. Case by case against the old
two-branch body:

- Shutter bit set, shutter display resolved. Before, `hides` was true and
  it returned `self.shutter_display`, which is `Some`. After, `hit` returns
  `Shutter` and the arm returns the same `Some`. Unchanged.
- Shutter bit set, no shutter display. `hides` is false whenever
  `shutter_display` is `None`, so both bodies fall through to the overlay
  test and return the overlay value or `None` alike.
- Overlay hit, no shutter hit. `Some(self.overlay_display)` in both.
- No hit. `None` in both.

The precedence now has one body, in `hit`.

## (3) N2, MaskHit in the LLD

`public-api.md` now reads "`PresentationMask`, `MaskDisplay`, `MaskHit` and
`MaskError`". `crates/ocelli-pixel/src/lib.rs:50` is
`pub use mask::{MaskDisplay, MaskError, MaskHit, PresentationMask};` and
`mask.rs:60` declares `pub enum MaskHit`. The sentence matches the export.

## (4) N3, the toggle answers on a waveform

The new line at `page.html:3988` is
`if (activeViewport()?.signalDisplayed && !remoteOwns(activeViewport())) { status.textContent = "Not available on a waveform."; }`,
which is character for character the guard F-265's sibling controls use at
lines 4052, 5394, 10146 and others, writing to the same `status` element
(`const status` at line 1303). It fires only when the active viewport is a
local waveform. It has no `return`, right for a page-wide flag, and the loop
still skips every shown local waveform. No declaration was added, so no
duplicate top-level name is possible.

## (5) Voice
The added doc sentence and the added page comment carry no em-dash and no
prose semicolon. The only semicolons in the diff are JavaScript statement
terminators.

## Verdict

All three pass 2 nits are repaired as named, the returned values of
`display_value` are unchanged in every case, and nothing outside the three
files moved. c05b42b6 is the tree to compose.

0D/0S/0N
