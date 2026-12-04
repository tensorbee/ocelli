# S49 browser and native test compatibility review

Date 2026-12-04. Reviewed the tests after `44e8a77d` with local DGX
GLM-5.3-Flash-EXL3. The confirmation found zero defects in the four test
repairs below.

- Linux viewer-browser attempts 2 and 3 reported missing cuts in the
  slice-intersection rows before marks and DICOMweb. The revised test
  waits for the fixture paints and drains the link requests before
  observing the cuts. The hold is armed before the scroll. Both rows
  passed locally with their original cut counts and movement assertions.
- The old page-port counter rejected the bare null wakeups used by the
  new React scheduler. The revised worker probe still rejects every
  payload and transfer on a page port and every post on a worker port.
  A null post before each imaging port was assigned failed the check.
  The restored worker suite passed.
- The Linux pooled-server test read the workspace census before a
  queued worker could publish the returned grey buffer. The test waits
  for both distinct decode queues before the same census assertions.
  The focused native test passed.
- The Linux LW6 frame had 64 by 66 coded storage for the 64 by 64
  fixture. The test now checks the exact visible rectangle and its
  containment in coded storage. It retains the exact painted byte and
  frame close assertions. Adding one row to the observed rectangle failed
  the intended assertion. The restored Chrome library suite passed.

The subsequent local viewer gate exposed one more native-select assumption.
The interpolation case pressed the Window Level shortcut while the Radix
trigger still held focus, so the viewer received no shortcut. The browser
cases explicitly return focus to a viewer toolbar button before the next
viewer shortcut. The interpolation case also waits for the committed drag
or reset paint. The exact pixel assertions stay in place.

The remote interpolation case also found that the canvas covered the
visible picker and intercepted the pointer. The cell places the picker
above the remote canvas so the existing real click reaches it. The
picker still keeps its pointer events out of the imaging tools.
