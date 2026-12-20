# Current sprint, S58

**Milestone**: M15, The WebGPU compute subsystem.
**Branch**: `sprint/s58`
**Opened**: 2026-12-20
**Goal**: Deliver denoise, smooth, sharpen and gradient filters from the
viewer controls through to the displayed image.

| F-ID | Epic ref | Story | Layer | Est | Status |
|------|----------|-------|-------|-----|--------|
| F-127 | E31.3 | End-to-end viewer filtering with denoise, smooth, sharpen and gradient | All | 10w | pending |

## What this sprint is

F-127 connects the showcase viewer to the Rust filters on the shared
compute subsystem. Choose a filter in Image, adjust its settings in
View and see the result in the active viewport. Include any changes
needed in the native folder viewer server and preview path. Users can
turn filtering off to restore the original view.

## What is carried in

S57 closed at tag `s57` with F-126 complete. Nothing was carried forward.

## Dependency order

F-127 depends on F-125, which is complete.

## Verification host

Use the equipped Mac for native and browser acceptance. A Windows
host is unavailable. S58 makes no Windows verification claim and
does not depend on the Windows port in F-312.

## The defect class this sprint is exposed to

A filter can read across a row boundary, treat padding as signal or
reuse a value that another invocation has already filtered. These errors
can create a false edge in a uniform area or shift a real edge by a pixel.
A late preview can also replace a newer slice or reapply a filter after
the user turns it off.

## What done means

Check the filters against independently calculated results for constant
regions, isolated impulses and ramps, including the image boundaries.
Verify the declared behavior on each rendering tier, including fallback
or named unavailability. Exercise all four filters through the release
viewer's visible controls with pointer and keyboard. Check the displayed
pixels against independent expectations after changing settings and
after turning filtering off. Check that switching tabs preserves the
view and that late results cannot overwrite a newer selection. Update
the capability matrix and browser workflow coverage.
