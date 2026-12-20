# F-123 chunk-cost review, pass 1

**Reviewed**: staged tree `c7c1dd943957f751658775faa2725485a007ddf8` against `d0ce81c3`.
**Reviewer**: Independent Codex reviewer.
**Result**: 4 defects, 0 smells, 1 nitpick.

1. Apply changed the stored camera before the worker request. A resize
   could invalidate the price before the next frame and publish the
   proposed zoom at a different extent.
2. The native price operation allowed a request to change pan, orientation
   or Depth alongside zoom.
3. The browser case did not measure native brick uploads or bindings, or
   exercise refusal and retry through the proposal control.
4. The More capability table still called the estimate planned.

An empty zoom field left Preview enabled. The review verified the use of
padded cell bytes, all indirection entries and the shared volume selector
and footprint. Source review only. The initial Tier A and B checks did not
cover the late layout or capacity cases.
