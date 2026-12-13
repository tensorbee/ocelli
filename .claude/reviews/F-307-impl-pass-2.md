# F-307 implementation, review pass 2

Reviewer: Codex design_320, independent of the production changes.
Target base `e5565e8fc5a411d29688438a760e3db61285727d`. The working
StackViewport blob was `aa754f75de3e8a4dfe529fe1f4b5ea5157bedf00` and the
trial adapter blob was `105b69c2887a45ae7c36c7b7a0708985f3e1d7f8`.

**Count: 1 defect, 0 smells, 0 nitpicks.**

The four pass 1 causes were addressed. The draft save retained its source
dimensions. Invert was read again after a held first frame. Focused
Refine and adapter checks passed 29 cases. A separate Chrome geometry run
at DPR 2 matched anisotropic landmark motion on both engines and kept the
fitted Ocelli bounds stable after a resize and Invert.

A composition case remained. While the next series was held, changing
Invert ran the general display effect. That effect could send the previous
series' manual window and camera to the worker before the new frame first
painted. The subsequent reset corrected the frame asynchronously. Keep the
opening series' default display in force through that first paint while
applying the current Invert intent.
