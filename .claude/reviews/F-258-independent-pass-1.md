# F-258 review, pass 1

**Reviewed**: `aaa2593d183a752737f0dc86c8a8697ef05e3539`
**Author / reviewer**: Codex implementation and independent reviewer qual_review
**Result**: 2 defects, 0 smells, 0 nitpicks

The reviewed tree was `76794f7298f12dece154f5c0ad7efe93aae390a8`.
The exact feature floor, approved corpus and primary Documents replay
have direct zero exits. The standing viewer browser receipt is from an
earlier head. Quiet AC8 timing remains open. The reviewer read the
exact tree and its evidence without running new builds or browsers.

## Defects

1. Rendered capture loses the applied GSPS pixel aspect. The approved
   crop, aspect and contrast requirement is in the design at lines
   155 through 165. In `examples/folder-viewer/src/page.html`, the
   presentation overlay applies its aspect in the visible stage,
   but the capture call passes only its canvas and source identity.
   The two-by-two positive fixture displays at two to one and its
   captured SC omits Pixel Aspect Ratio. Preserve the display aspect
   using the supported DICOM attribute without changing the pixel
   extent or bytes. Extend the independent readback in
   `examples/folder-viewer/tests/browser/documents.mjs`.

2. A successful DICOMweb stack activation leaves local GSPS state
   underneath the remote frame. Show local clears remote ownership
   before the local presentation owner check, so the old state can
   reappear when the unchanged local image is shown again. Pending
   preview replies can also carry the old local identity across the
   transition. Retire the applied and pending states when remote
   activation commits. Exercise the public remote and local controls
   with both an applied state and a delayed reply.

The reviewer found no further defect in the inspected remote source
references, acquired-slice mapping, derived-volume references or
worker capture cancellation.
