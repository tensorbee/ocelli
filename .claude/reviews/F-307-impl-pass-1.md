# F-307 implementation, review pass 1

Reviewer: Codex design_321, independent of the trial production changes.
Target base `e5565e8fc5a411d29688438a760e3db61285727d`. The working
StackViewport blob was `19c4d4dcce012f73d36054e2131bac91715b9c7b` and the
trial adapter blob was `6f2e9950252fe12f44c203aee69366a6331552ed`.

**Count: 4 defects, 0 smells, 0 nitpicks.**

1. A rectangle draft could be saved while the next frame was loading.
   The hidden overlay cleared the map and the save used zero dimensions.
   After presentation, the save could instead use the next image's
   dimensions with the original rectangle and frame range.
2. A new series captured invert before the initial request and then
   reapplied that value after presentation. A change during the request
   was lost by the trial. The incumbent reads invert at completion.
3. A centered fitted view reused the old absolute scale after its host
   resized. That could crop the view where the incumbent refits.
4. The trial converted both pan axes with the same scale. The incumbent
   applies the physical spacing factor independently per axis. On the
   approved anisotropic CT, an equal image-pixel shift moves the row
   direction twice as far as the column direction.

Whitespace passed. The source review checked that the shared pool closes
after its last view, that both adapters interpret the trailing client-side
frame selector, and that prefetch is tied to the presented frame.
