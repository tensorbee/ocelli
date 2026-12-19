# Migration

**F-IDs that contributed:** F-108, F-106, F-107, F-109, F-306, F-307, F-322, F-328
**Last updated:** 2026-12-19

The library enables on a plain DOM element. `enableElement` in
`packages/core` registers one element and dispatches Ocelli event names on
it. The pump still drains the ring once per frame. Decision D1 keeps this
a new API. `cornerstone.enable` is not rewritten.

Stack viewports move first, then MPR, then 3D. `setKindEnabled` keeps
that order. `shadowDivergence` is the count the caller reads before a
flag flips.

`attachSideBySide` stores one Ocelli element and one neighbour. The same
object cannot be both. Release disables only the Ocelli element. The
neighbour keeps listeners this package did not register. The other library
is not imported.

`setKindEnabled` stores three kind flags. They start off. Stack turns on
before MPR, and MPR turns on before volume. `enableFlagged` enables an
element only while that kind is on. Turning the kind off disables the
elements this module enabled. A mount that turns the kind off does not
leave the element dispatching. The other library is not imported.

`shadowDivergence` counts samples whose absolute difference is greater
than an integer limit from 0 to 255. Unequal lengths return nothing. A
limit outside that range returns nothing. The buffers are not written.
The function does not render and does not import the other library.

`rewriteListenerNames` rewrites a string literal that is the first argument
of `addEventListener` or `removeEventListener` when `CORNERSTONE_EVENT_MAP`
gives that cornerstone name an Ocelli name. `ELEMENT_ENABLED` becomes
`viewport.mounted`. `CAMERA_MODIFIED` stays, because that row does not name
an Ocelli event. A template literal stays. The function does not write a
file and it does not copy the 103-row map.

F-306 adds `docs/guides/legacy-cornerstone.md`, user documentation for an
application on cornerstone-core 2.6.1 with cornerstoneWADOImageLoader
4.1.5. This document stays the design record for cornerstone3D event
names. The guide maps each legacy name to the stack view of F-301 and its
siblings, and states the behaviour that differs with the source of each
number. `docs/guides/legacy-cornerstone-names.json` is its committed name
list, and `scripts/guide_census.py` checks the guide against that list and
against the built declarations in the `packages` gate. With `--target` it
also checks the list against the migration target's source, read only.

## Trial of the legacy application

The local dicom-tools-demo trial starts from `feature/operator-workspace`.
Its Study, Refine, Assurance and Release viewers share the target's
`StackViewport`. A per-view flag selects the engine. The application
keeps ownership of linked display state, mask shapes, report bounds, routes
and session state. The Ocelli path installs the three local tarballs and
shares one decode pool on the page. Each view owns its render worker and
destroys its canvas on session clear before the app's generic canvas reset.

The adapter moves the trailing client frame selector into the stack entry.
The consumer expects a complete Part 10 file at the URL that precedes it.
The trial exercised this contract on synthetic responses. The F-299 AC16
check of live route responses remains operator-owned.

For PET smoothing, import the stack APIs from `@ocelli/core` and pass
`petInterpolation: "linear"` to `createStackView`, or to
`OcelliStackView` in a React integration. The packaged option replaces
the target's installed-file PET patch. Stage both Wasm modules from the
matching `@ocelli/wasm` package. Keep the target's existing CSS-pixel
overlay mapping.
Overlay drawing and hit testing use the currently presented frame's affine
in CSS pixels. Changing the requested slice suppresses interaction with
the old frame and cancels an unfinished mask gesture. A completed rectangle
draft retains the dimensions captured on its drawing slice while the user
edits its range.

The legacy scale uses the shorter physical axis as its unit. The trial
reads both magnifications from the presented affine, uses their ratio to
recover the base fit, and translates each legacy pan component into CSS
pixels using its own axis magnification. A centered fitted frame refits
when the host size changes. See the legacy guide for the conversion and
the local trial for browser evidence at DPR 2.

The local trial commit is `966ff9d808a030806c803f9397e9619b0977bb18`.
The production browser matrix exercised all nine target stack sites using
synthetic inputs. The [stack comparison](benchmarks.md#profiling-and-the-application-comparison-f-322)
uses this checked-in build for the baseline and all Cornerstone runs.
Ocelli joins a matching in-flight prefetch when a slice becomes current.
A failed prefetch still permits a demand fetch. A new stack invalidates
the join, including when the next stack starts on the same index.

The legacy canvas stays at CSS resolution at DPR 2. Compare at DPR 1 for
equal output grids. Both use the same corner-origin coordinates in CSS
pixels, with the centre of the first pixel at (0.5, 0.5) in image space.
